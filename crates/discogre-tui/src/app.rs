//! État de la TUI et gestion des touches (sans entrée/sortie : testable).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use discogre_config::{BUILTIN_PROFILES, Config};
use discogre_core::cd::{CdAnalysis, CdJob};
use discogre_core::dvd::{DvdAnalysis, DvdJob, StreamSelection};
use discogre_core::{Analysis, DiscMap, ProgressEvent, Stage};
use discogre_detect::{DriveStatus, OpticalDrive};
use discogre_dvd::select::MIN_DURATION_SECS;
use discogre_metadata::AlbumMetadata;
use std::path::PathBuf;
use std::time::Instant;

/// Message reçu des threads de travail.
#[derive(Debug)]
pub enum Msg {
    Analysis(Result<Analysis, String>),
    Event(ProgressEvent),
    JobDone(Result<PathBuf, String>),
}

/// Action demandée à la boucle principale.
#[derive(Debug)]
pub enum Action {
    Quit,
    RefreshDrives,
    Analyze(PathBuf),
    StartDvd(Box<DvdJob>),
    StartCd(Box<CdJob>),
    Cancel,
}

#[derive(Debug, Clone)]
pub struct DriveEntry {
    pub path: PathBuf,
    pub name: String,
    pub status: Option<DriveStatus>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DvdFocus {
    Titles,
    Audio,
    Subtitles,
}

pub struct DvdView {
    pub analysis: Box<DvdAnalysis>,
    /// Titres affichés (≥ 1 min).
    pub titles: Vec<u32>,
    pub cursor: usize,
    pub focus: DvdFocus,
    pub audio: Vec<bool>,
    pub subs: Vec<bool>,
    pub audio_cursor: usize,
    pub sub_cursor: usize,
}

impl DvdView {
    fn new(analysis: Box<DvdAnalysis>) -> Self {
        let mut titles: Vec<u32> = analysis
            .disc
            .titles
            .iter()
            .filter(|t| t.duration_secs >= MIN_DURATION_SECS)
            .map(|t| t.index)
            .collect();
        if titles.is_empty() {
            titles = analysis.disc.titles.iter().map(|t| t.index).collect();
        }
        let cursor = analysis
            .selection
            .main
            .and_then(|m| titles.iter().position(|t| *t == m))
            .unwrap_or(0);
        let mut v = Self {
            analysis,
            titles,
            cursor,
            focus: DvdFocus::Titles,
            audio: vec![],
            subs: vec![],
            audio_cursor: 0,
            sub_cursor: 0,
        };
        v.reset_streams();
        v
    }

    pub fn current(&self) -> Option<&discogre_dvd::DvdTitle> {
        self.titles
            .get(self.cursor)
            .and_then(|i| self.analysis.disc.title(*i))
    }

    fn reset_streams(&mut self) {
        let (a, s) = self
            .current()
            .map(|t| (t.audio_streams.len(), t.subtitle_streams.len()))
            .unwrap_or((0, 0));
        self.audio = vec![true; a];
        self.subs = vec![true; s];
        self.audio_cursor = 0;
        self.sub_cursor = 0;
    }

    fn selection(&self) -> StreamSelection {
        let pick = |v: &[bool]| {
            (!v.iter().all(|b| *b)).then(|| {
                v.iter()
                    .enumerate()
                    .filter(|(_, b)| **b)
                    .map(|(i, _)| i)
                    .collect()
            })
        };
        StreamSelection {
            audio: pick(&self.audio),
            subtitles: pick(&self.subs),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditTarget {
    TrackTitle(u32),
    AlbumTitle,
    AlbumArtist,
}

pub struct Edit {
    pub target: EditTarget,
    pub buffer: String,
}

pub struct CdView {
    pub analysis: Box<CdAnalysis>,
    pub release: usize,
    pub album: AlbumMetadata,
    pub tracks: Vec<u32>,
    pub selected: Vec<bool>,
    pub cursor: usize,
    pub edit: Option<Edit>,
}

impl CdView {
    fn new(analysis: Box<CdAnalysis>) -> Self {
        let tracks: Vec<u32> = analysis.toc.audio_tracks().map(|t| t.number).collect();
        let album = analysis
            .releases
            .first()
            .cloned()
            .unwrap_or_else(|| AlbumMetadata::unknown(&tracks));
        Self {
            selected: vec![true; tracks.len()],
            analysis,
            release: 0,
            album,
            tracks,
            cursor: 0,
            edit: None,
        }
    }

    fn track_title(&self, n: u32) -> String {
        self.album
            .track(n)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| format!("Piste {n}"))
    }

    fn set_track_title(&mut self, n: u32, title: String) {
        if let Some(t) = self.album.tracks.iter_mut().find(|t| t.number == n) {
            t.title = title;
        } else {
            let mut unknown = AlbumMetadata::unknown(&[n]);
            let mut t = unknown.tracks.remove(0);
            t.title = title;
            self.album.tracks.push(t);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageState {
    Pending,
    Running,
    Done,
}

pub struct ProgressView {
    pub title: String,
    pub stages: Vec<(Stage, StageState)>,
    pub current: u64,
    pub total: u64,
    pub message: String,
    pub log: Vec<String>,
    pub started: Instant,
    /// Point de référence pour l'ETA de l'étape courante.
    pub anchor: Option<(Instant, u64)>,
    pub cancelling: bool,
    /// Carte des secteurs du titre (DVD) et fraction lue.
    pub disc: Option<(DiscMap, f64)>,
}

impl ProgressView {
    fn new(title: String, stages: &[Stage]) -> Self {
        Self {
            title,
            stages: stages.iter().map(|s| (*s, StageState::Pending)).collect(),
            current: 0,
            total: 0,
            message: String::new(),
            log: Vec::new(),
            started: Instant::now(),
            anchor: None,
            cancelling: false,
            disc: None,
        }
    }

    /// Secondes restantes estimées pour l'étape courante.
    pub fn eta_secs(&self) -> Option<u64> {
        let (t0, v0) = self.anchor?;
        let elapsed = t0.elapsed().as_secs_f64();
        let done = self.current.saturating_sub(v0) as f64;
        if elapsed < 3.0 || done <= 0.0 || self.total == 0 {
            return None;
        }
        let rate = done / elapsed;
        Some((self.total.saturating_sub(self.current) as f64 / rate) as u64)
    }

    fn apply(&mut self, e: ProgressEvent) {
        match e {
            ProgressEvent::StageChanged(s) => {
                for (st, state) in &mut self.stages {
                    if *state == StageState::Running {
                        *state = StageState::Done;
                    }
                    if *st == s && s != Stage::Done {
                        *state = StageState::Running;
                    }
                }
                self.current = 0;
                self.total = 0;
                self.message.clear();
                self.anchor = None;
            }
            ProgressEvent::Progress {
                current,
                total,
                message,
            } => {
                if total > 0 && self.anchor.is_none() {
                    self.anchor = Some((Instant::now(), current));
                }
                self.current = current;
                self.total = total;
                self.message = message;
            }
            ProgressEvent::Warning(w) => self.log.push(format!("⚠ {w}")),
            ProgressEvent::Log(l) => self.log.push(l),
            ProgressEvent::Finished { output_path } => {
                self.log.push(format!("→ {}", output_path.display()))
            }
            ProgressEvent::Error(e) => self.log.push(format!("✗ {e}")),
            ProgressEvent::DiscMap(m) => self.disc = Some((m, 0.0)),
            ProgressEvent::DiscRead(f) => {
                if let Some((_, read)) = &mut self.disc {
                    *read = f;
                }
            }
        }
    }
}

pub enum Screen {
    Home {
        cursor: usize,
    },
    Analyzing {
        device: PathBuf,
        since: Instant,
    },
    Dvd(Box<DvdView>),
    Cd(Box<CdView>),
    Progress(Box<ProgressView>),
    Done {
        result: Result<PathBuf, String>,
        log: Vec<String>,
    },
}

pub struct App {
    pub config: Config,
    pub profiles: Vec<String>,
    pub profile: usize,
    pub drives: Vec<DriveEntry>,
    /// Source passée en argument (`--device`), proposée en tête de liste.
    pub device: PathBuf,
    pub screen: Screen,
    /// Message d'état (erreur d'analyse…) affiché sur l'accueil.
    pub notice: Option<String>,
    pub running: bool,
}

impl App {
    pub fn new(config: Config, device: PathBuf) -> Self {
        let mut profiles: Vec<String> = BUILTIN_PROFILES.iter().map(|s| s.to_string()).collect();
        for p in config.profiles.keys() {
            if !profiles.contains(p) {
                profiles.push(p.clone());
            }
        }
        let profile = profiles
            .iter()
            .position(|p| *p == config.general.default_profile)
            .unwrap_or(0);
        Self {
            config,
            profiles,
            profile,
            drives: Vec::new(),
            device,
            screen: Screen::Home { cursor: 0 },
            notice: None,
            running: true,
        }
    }

    /// Lecteurs détectés ; la source demandée est ajoutée si ce n'est pas un lecteur listé.
    pub fn set_drives(&mut self, drives: Vec<OpticalDrive>) {
        self.drives = drives
            .into_iter()
            .map(|d| DriveEntry {
                status: discogre_detect::drive_status(&d.path).ok(),
                name: format!("{} {}", d.vendor, d.model).trim().to_string(),
                path: d.path,
            })
            .collect();
        if !self.drives.iter().any(|d| d.path == self.device) {
            self.drives.insert(
                0,
                DriveEntry {
                    path: self.device.clone(),
                    name: String::new(),
                    status: discogre_detect::drive_status(&self.device).ok(),
                },
            );
        }
    }

    pub fn profile_name(&self) -> &str {
        &self.profiles[self.profile]
    }

    pub fn is_editing(&self) -> bool {
        matches!(&self.screen, Screen::Cd(v) if v.edit.is_some())
    }

    pub fn on_msg(&mut self, msg: Msg) {
        match msg {
            Msg::Analysis(Ok(Analysis::Dvd(a))) => {
                self.screen = Screen::Dvd(Box::new(DvdView::new(a)))
            }
            Msg::Analysis(Ok(Analysis::Cd(a))) => {
                self.screen = Screen::Cd(Box::new(CdView::new(a)))
            }
            Msg::Analysis(Err(e)) => {
                self.notice = Some(e);
                self.screen = Screen::Home { cursor: 0 };
            }
            Msg::Event(e) => {
                if let Screen::Progress(p) = &mut self.screen {
                    p.apply(e);
                }
            }
            Msg::JobDone(result) => {
                let log = match &mut self.screen {
                    Screen::Progress(p) => std::mem::take(&mut p.log),
                    _ => Vec::new(),
                };
                self.screen = Screen::Done { result, log };
            }
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Option<Action> {
        let ctrl_c =
            key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
        if self.is_editing() {
            return self.on_edit_key(key);
        }
        if ctrl_c || key.code == KeyCode::Char('q') {
            return match &mut self.screen {
                // Pendant un rip : la première demande annule, la seconde quitte.
                Screen::Progress(p) if !p.cancelling => {
                    p.cancelling = true;
                    Some(Action::Cancel)
                }
                _ => {
                    self.running = false;
                    Some(Action::Quit)
                }
            };
        }
        let up = matches!(key.code, KeyCode::Up | KeyCode::Char('k'));
        let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
        let n_drives = self.drives.len();
        match &mut self.screen {
            Screen::Home { cursor } => {
                if up {
                    *cursor = cursor.saturating_sub(1);
                } else if down && *cursor + 1 < n_drives {
                    *cursor += 1;
                }
                match key.code {
                    KeyCode::Char('r') => Some(Action::RefreshDrives),
                    KeyCode::Enter => {
                        let path = self.drives.get(*cursor).map(|d| d.path.clone())?;
                        self.notice = None;
                        self.screen = Screen::Analyzing {
                            device: path.clone(),
                            since: Instant::now(),
                        };
                        Some(Action::Analyze(path))
                    }
                    _ => None,
                }
            }
            Screen::Analyzing { .. } => None,
            Screen::Dvd(v) => {
                match key.code {
                    KeyCode::Esc => {
                        self.screen = Screen::Home { cursor: 0 };
                        return None;
                    }
                    KeyCode::Tab => {
                        v.focus = match v.focus {
                            DvdFocus::Titles => DvdFocus::Audio,
                            DvdFocus::Audio => DvdFocus::Subtitles,
                            DvdFocus::Subtitles => DvdFocus::Titles,
                        };
                    }
                    KeyCode::Char('p') => {
                        self.profile = (self.profile + 1) % self.profiles.len();
                    }
                    KeyCode::Char(' ') => match v.focus {
                        DvdFocus::Audio => {
                            if let Some(b) = v.audio.get_mut(v.audio_cursor) {
                                *b = !*b;
                            }
                        }
                        DvdFocus::Subtitles => {
                            if let Some(b) = v.subs.get_mut(v.sub_cursor) {
                                *b = !*b;
                            }
                        }
                        DvdFocus::Titles => {}
                    },
                    KeyCode::Enter => return self.start_dvd(),
                    _ => {}
                }
                if up || down {
                    let (cur, len) = match v.focus {
                        DvdFocus::Titles => (&mut v.cursor, v.titles.len()),
                        DvdFocus::Audio => (&mut v.audio_cursor, v.audio.len()),
                        DvdFocus::Subtitles => (&mut v.sub_cursor, v.subs.len()),
                    };
                    let before = *cur;
                    if up {
                        *cur = cur.saturating_sub(1);
                    } else if *cur + 1 < len {
                        *cur += 1;
                    }
                    if v.focus == DvdFocus::Titles && *cur != before {
                        v.reset_streams();
                    }
                }
                None
            }
            Screen::Cd(v) => {
                if up {
                    v.cursor = v.cursor.saturating_sub(1);
                } else if down && v.cursor + 1 < v.tracks.len() {
                    v.cursor += 1;
                }
                match key.code {
                    KeyCode::Esc => self.screen = Screen::Home { cursor: 0 },
                    KeyCode::Char(' ') => {
                        if let Some(b) = v.selected.get_mut(v.cursor) {
                            *b = !*b;
                        }
                    }
                    KeyCode::Char('m') if v.analysis.releases.len() > 1 => {
                        v.release = (v.release + 1) % v.analysis.releases.len();
                        v.album = v.analysis.releases[v.release].clone();
                    }
                    KeyCode::Char('e') => {
                        if let Some(&n) = v.tracks.get(v.cursor) {
                            v.edit = Some(Edit {
                                target: EditTarget::TrackTitle(n),
                                buffer: v.track_title(n),
                            });
                        }
                    }
                    KeyCode::Char('a') => {
                        v.edit = Some(Edit {
                            target: EditTarget::AlbumTitle,
                            buffer: v.album.title.clone(),
                        })
                    }
                    KeyCode::Char('A') => {
                        v.edit = Some(Edit {
                            target: EditTarget::AlbumArtist,
                            buffer: v.album.artist.clone(),
                        })
                    }
                    KeyCode::Enter => return self.start_cd(),
                    _ => {}
                }
                None
            }
            Screen::Progress(p) => {
                if key.code == KeyCode::Char('c') && !p.cancelling {
                    p.cancelling = true;
                    return Some(Action::Cancel);
                }
                None
            }
            Screen::Done { .. } => {
                if matches!(key.code, KeyCode::Enter | KeyCode::Esc) {
                    self.screen = Screen::Home { cursor: 0 };
                    return Some(Action::RefreshDrives);
                }
                None
            }
        }
    }

    fn on_edit_key(&mut self, key: KeyEvent) -> Option<Action> {
        let Screen::Cd(v) = &mut self.screen else {
            return None;
        };
        let edit = v.edit.as_mut()?;
        match key.code {
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                edit.buffer.push(c)
            }
            KeyCode::Backspace => {
                edit.buffer.pop();
            }
            KeyCode::Esc => v.edit = None,
            KeyCode::Enter => {
                let Edit { target, buffer } = v.edit.take()?;
                let value = buffer.trim().to_string();
                if !value.is_empty() {
                    match target {
                        EditTarget::TrackTitle(n) => v.set_track_title(n, value),
                        EditTarget::AlbumTitle => v.album.title = value,
                        EditTarget::AlbumArtist => v.album.artist = value,
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn start_dvd(&mut self) -> Option<Action> {
        let Screen::Dvd(v) = &self.screen else {
            return None;
        };
        let title = v.current()?.clone();
        let config = match self.config.resolve(Some(self.profile_name()), None) {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(e.to_string());
                return None;
            }
        };
        let mut job = DvdJob::new(
            &v.analysis,
            &title,
            config.clone(),
            config.general.auto_eject,
        );
        job.streams = v.selection();
        let name = v.analysis.display_name().unwrap_or_else(|| "DVD".into());
        self.screen = Screen::Progress(Box::new(ProgressView::new(
            format!(
                "{name} — titre {} (profil {})",
                title.index,
                self.profile_name()
            ),
            &[
                Stage::Metadata,
                Stage::Extract,
                Stage::Encode,
                Stage::Verify,
                Stage::Tag,
            ],
        )));
        Some(Action::StartDvd(Box::new(job)))
    }

    fn start_cd(&mut self) -> Option<Action> {
        let Screen::Cd(v) = &self.screen else {
            return None;
        };
        let tracks: Vec<u32> = v
            .tracks
            .iter()
            .zip(&v.selected)
            .filter(|(_, s)| **s)
            .map(|(n, _)| *n)
            .collect();
        if tracks.is_empty() {
            return None;
        }
        let config = self.config.clone();
        let mut job = CdJob::new(
            &v.analysis,
            Some(v.release),
            Some(tracks),
            config.clone(),
            config.general.auto_eject,
        );
        job.album = v.album.clone();
        let title = format!("{} — {}", v.album.artist, v.album.title);
        self.screen = Screen::Progress(Box::new(ProgressView::new(
            title,
            &[
                Stage::Metadata,
                Stage::Extract,
                Stage::Verify,
                Stage::Encode,
                Stage::Tag,
            ],
        )));
        Some(Action::StartCd(Box::new(job)))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crossterm::event::KeyEvent;

    pub fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    pub fn cd_analysis() -> Box<CdAnalysis> {
        let toc = discogre_cd::Toc::from_offsets(1, &[0, 15000, 30000], 45000, &[]);
        Box::new(CdAnalysis {
            info: discogre_detect::DiscInfo {
                disc_type: discogre_detect::DiscType::CdAudio,
                label: None,
                size_bytes: 0,
                device_path: "/dev/sr0".into(),
                source: discogre_detect::SourceKind::Drive,
                status: DriveStatus::Ready,
            },
            musicbrainz_id: toc.musicbrainz_id(),
            toc,
            releases: vec![],
            warnings: vec![],
        })
    }

    pub fn app() -> App {
        let mut a = App::new(Config::default(), "/dev/sr0".into());
        a.drives = vec![DriveEntry {
            path: "/dev/sr0".into(),
            name: "Lecteur".into(),
            status: Some(DriveStatus::Ready),
        }];
        a
    }

    #[test]
    fn home_enter_starts_analysis_and_q_quits() {
        let mut a = app();
        assert!(
            matches!(a.on_key(key(KeyCode::Enter)), Some(Action::Analyze(p)) if p.as_path() == std::path::Path::new("/dev/sr0"))
        );
        assert!(matches!(a.screen, Screen::Analyzing { .. }));
        a.on_msg(Msg::Analysis(Err("pas de disque".into())));
        assert!(matches!(a.screen, Screen::Home { .. }));
        assert_eq!(a.notice.as_deref(), Some("pas de disque"));
        assert!(matches!(
            a.on_key(key(KeyCode::Char('q'))),
            Some(Action::Quit)
        ));
        assert!(!a.running);
    }

    #[test]
    fn cd_edit_select_and_start() {
        let mut a = app();
        a.on_msg(Msg::Analysis(Ok(Analysis::Cd(cd_analysis()))));
        // Désélectionner la piste 2, renommer la piste 1, l'album.
        a.on_key(key(KeyCode::Down));
        a.on_key(key(KeyCode::Char(' ')));
        a.on_key(key(KeyCode::Up));
        a.on_key(key(KeyCode::Char('e')));
        assert!(a.is_editing());
        for _ in 0.."Piste 1".len() {
            a.on_key(key(KeyCode::Backspace));
        }
        for c in "Intro q".chars() {
            a.on_key(key(KeyCode::Char(c)));
        }
        a.on_key(key(KeyCode::Enter));
        assert!(
            !a.is_editing(),
            "« q » tapé pendant l'édition ne quitte pas"
        );
        a.on_key(key(KeyCode::Char('a')));
        a.on_key(key(KeyCode::Esc));
        let Some(Action::StartCd(job)) = a.on_key(key(KeyCode::Enter)) else {
            panic!("rip CD attendu");
        };
        assert_eq!(job.tracks, [1, 3]);
        assert_eq!(job.album.track(1).unwrap().title, "Intro q");
        assert_eq!(job.album.title, "Album inconnu", "édition annulée");
        assert!(matches!(a.screen, Screen::Progress(_)));
    }

    #[test]
    fn progress_events_cancel_and_done() {
        let mut a = app();
        a.on_msg(Msg::Analysis(Ok(Analysis::Cd(cd_analysis()))));
        a.on_key(key(KeyCode::Enter));
        a.on_msg(Msg::Event(ProgressEvent::StageChanged(Stage::Extract)));
        a.on_msg(Msg::Event(ProgressEvent::Progress {
            current: 10,
            total: 100,
            message: "piste 1".into(),
        }));
        a.on_msg(Msg::Event(ProgressEvent::Warning("rayure".into())));
        if let Screen::Progress(p) = &a.screen {
            assert_eq!(p.current, 10);
            assert!(p.stages.contains(&(Stage::Extract, StageState::Running)));
            assert_eq!(p.log, ["⚠ rayure"]);
        } else {
            panic!();
        }
        assert!(matches!(
            a.on_key(key(KeyCode::Char('q'))),
            Some(Action::Cancel)
        ));
        assert!(a.running, "la première demande annule seulement");
        a.on_msg(Msg::JobDone(Err("opération annulée".into())));
        let Screen::Done { result, log } = &a.screen else {
            panic!()
        };
        assert!(result.is_err());
        assert_eq!(log.len(), 1);
        assert!(matches!(
            a.on_key(key(KeyCode::Enter)),
            Some(Action::RefreshDrives)
        ));
    }
}
