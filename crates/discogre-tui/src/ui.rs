//! Rendu ratatui des écrans.

use crate::app::{
    App, CdView, DvdFocus, DvdView, HomeFocus, JobView, ProgressView, Screen, StageState,
};
use discogre_dvd::format_duration;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Borders, Cell, Gauge, List, ListItem, ListState, Paragraph, Row, Table, TableState, Wrap,
};

const ACCENT: Color = Color::Cyan;

/// Largeur minimale laissée au contenu à côté de l'ogre.
const MASCOT_MIN_CONTENT: u16 = 40;
/// Lignes de la bulle au-dessus de l'ogre.
const BUBBLE_LINES: u16 = 3;

/// Réserve une colonne à droite pour l'ogre s'il tient (plein format, sinon
/// demi-format), l'y dessine avec sa réplique, et renvoie la zone restante.
fn with_mascot(f: &mut Frame, area: Rect, app: &App) -> Rect {
    if !app.config.general.mascot {
        return area;
    }
    for half in [false, true] {
        let (w, h) = crate::mascot::size(half);
        let panel_w = w + 2;
        if area.width < MASCOT_MIN_CONTENT + panel_w || area.height < h + BUBBLE_LINES {
            continue;
        }
        let [rest, panel] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(panel_w)]).areas(area);
        let (anim, frame, line) = app.mascot.frame(std::time::Instant::now());
        // Pieds en bas du panneau, bulle juste au-dessus de la tête.
        let sprite = Rect::new(panel.x + 1, panel.bottom() - h, w, h);
        let head = crate::mascot::render(anim, frame, half, sprite, f.buffer_mut());
        let text = Paragraph::new(format!("« {line} »"))
            .centered()
            .wrap(Wrap { trim: true })
            .style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::ITALIC),
            );
        let n = wrapped_lines(line, w.saturating_sub(4)).min(BUBBLE_LINES);
        let y = head.saturating_sub(n).max(panel.y);
        f.render_widget(text, Rect::new(sprite.x, y, w, n));
        return rest;
    }
    area
}

fn selected_style() -> Style {
    Style::default()
        .bg(Color::DarkGray)
        .add_modifier(Modifier::BOLD)
}

fn block(title: &str, focused: bool) -> Block<'_> {
    let b = Block::default()
        .borders(Borders::ALL)
        .title(format!(" {title} "));
    if focused {
        b.border_style(Style::default().fg(ACCENT))
    } else {
        b
    }
}

pub fn draw(f: &mut Frame, app: &App) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .areas(f.area());
    let screen_name = match &app.screen {
        Screen::Home { .. } => "Accueil",
        Screen::Analyzing { .. } => "Analyse",
        Screen::Dvd(_) => "DVD",
        Screen::Cd(_) => "CD audio",
        Screen::Job(id) => match app.job(*id) {
            Some(j) if j.is_running() => "Rip en cours",
            _ => "Terminé",
        },
    };
    let running = app.running_jobs();
    f.render_widget(
        Line::from(vec![
            Span::styled(
                " discogre ",
                Style::default().fg(Color::Black).bg(ACCENT).bold(),
            ),
            Span::raw(format!(" {screen_name}")),
            Span::raw(format!("   profil : {}", app.profile_name())).dim(),
            Span::raw(if running > 0 {
                format!("   {running} rip(s) en cours")
            } else {
                String::new()
            })
            .fg(ACCENT),
        ]),
        header,
    );
    let help = match &app.screen {
        Screen::Home { .. } if app.home_focus == HomeFocus::Jobs => {
            "↑↓ choisir  Entrée ouvrir  d retirer (terminé)  Tab sources  q quitter"
        }
        Screen::Home { .. } if !app.jobs.is_empty() => {
            "↑↓ choisir  Entrée analyser  Tab rips  r rafraîchir  q quitter"
        }
        Screen::Home { .. } => "↑↓ choisir  Entrée analyser  r rafraîchir  q quitter",
        Screen::Analyzing { .. } => "analyse du disque…  q quitter",
        Screen::Dvd(_) => {
            "↑↓ naviguer  Tab panneau  Espace cocher  p profil  Entrée ripper  Échap retour"
        }
        Screen::Cd(v) if v.edit.is_some() => "saisie : Entrée valider  Échap annuler",
        Screen::Cd(_) => {
            "↑↓ naviguer  Espace cocher  e titre  a album  A artiste  m édition  Entrée ripper  Échap retour"
        }
        Screen::Job(id) => match app.job(*id) {
            Some(j) if j.is_running() && !j.drive_busy => {
                "Échap accueil (le rip continue, lecteur libre)  c annuler  q quitter"
            }
            Some(j) if j.is_running() => "Échap accueil (le rip continue)  c annuler  q quitter",
            _ => "Entrée/Échap accueil  q quitter",
        },
    };
    f.render_widget(Line::from(help).dim(), footer);

    match &app.screen {
        Screen::Home { cursor } => draw_home(f, body, app, *cursor),
        Screen::Analyzing { device, since } => {
            let body = with_mascot(f, body, app);
            let dots = ".".repeat((since.elapsed().as_millis() / 400 % 4) as usize);
            let p = Paragraph::new(format!(
                "\nAnalyse de {}{dots}\n\nLecture de la table des matières, des IFO et des métadonnées en ligne.",
                device.display()
            ))
            .wrap(Wrap { trim: true })
            .block(block("Analyse", true));
            f.render_widget(p, body);
        }
        Screen::Dvd(v) => draw_dvd(f, body, v),
        Screen::Cd(v) => draw_cd(f, body, v),
        Screen::Job(id) => match app.job(*id) {
            Some(JobView {
                result: Some(result),
                view,
                ..
            }) => {
                let body = with_mascot(f, body, app);
                draw_done(f, body, result, &view.log)
            }
            Some(j) => draw_progress(f, body, app, &j.view),
            None => {}
        },
    }
}

/// Nombre de lignes d'un texte coupé aux espaces sur `width` colonnes
/// (approximation suffisante pour caler la bulle de l'ogre).
fn wrapped_lines(text: &str, width: u16) -> u16 {
    let width = width.max(1) as usize;
    let (mut lines, mut cur) = (1, 0);
    for word in text.split_whitespace() {
        let n = word.chars().count();
        if cur > 0 && cur + 1 + n > width {
            lines += 1;
            cur = n;
        } else {
            cur += n + usize::from(cur > 0);
        }
    }
    lines
}

/// Ligne de résumé d'un rip pour l'accueil.
fn job_line(j: &JobView) -> Line<'static> {
    let v = &j.view;
    match &j.result {
        Some(Ok(p)) => Line::from(format!("✓ {} → {}", v.title, p.display())).fg(Color::Green),
        Some(Err(e)) => Line::from(format!("✗ {} : {e}", v.title)).fg(Color::Red),
        None => {
            let stage = v
                .stages
                .iter()
                .find(|(_, s)| *s == StageState::Running)
                .map(|(s, _)| s.to_string())
                .unwrap_or_else(|| "démarrage".into());
            let pct = if v.total > 0 {
                format!(" {:.0} %", v.current as f64 * 100.0 / v.total as f64)
            } else {
                String::new()
            };
            let eta = v
                .eta_secs()
                .map(|s| format!(" — reste {}", format_duration(s as f64)))
                .unwrap_or_default();
            let drive = if j.drive_busy {
                format!("  [lit {}]", j.drive.display())
            } else {
                String::new()
            };
            let cancel = if v.cancelling { " (annulation…)" } else { "" };
            Line::from(format!("● {} — {stage}{pct}{eta}{drive}{cancel}", v.title)).fg(ACCENT)
        }
    }
}

fn draw_home(f: &mut Frame, area: Rect, app: &App, cursor: usize) {
    let area = with_mascot(f, area, app);
    let jobs_h = if app.jobs.is_empty() {
        0
    } else {
        (app.jobs.len() as u16 + 2).min(area.height / 2)
    };
    let [list_area, jobs_area, notice_area] = Layout::vertical([
        Constraint::Min(3),
        Constraint::Length(jobs_h),
        Constraint::Length(4),
    ])
    .areas(area);
    if jobs_h > 0 {
        let focused = app.home_focus == HomeFocus::Jobs;
        let items: Vec<ListItem> = app
            .jobs
            .iter()
            .map(|j| ListItem::new(job_line(j)))
            .collect();
        let list = List::new(items)
            .block(block("Rips", focused))
            .highlight_style(selected_style())
            .highlight_symbol("▶ ");
        let mut state = ListState::default().with_selected(focused.then_some(app.job_cursor));
        f.render_stateful_widget(list, jobs_area, &mut state);
    }
    let items: Vec<ListItem> = app
        .drives
        .iter()
        .map(|d| {
            let status = d
                .status
                .map(|s| s.to_string())
                .unwrap_or_else(|| "image / dossier".into());
            let busy = if app.drive_busy(&d.path) {
                " — lecture en cours"
            } else {
                ""
            };
            ListItem::new(format!(
                "{}  {}  ({status}){busy}",
                d.path.display(),
                d.name
            ))
        })
        .collect();
    let empty = items.is_empty();
    let sources_focused = app.home_focus == HomeFocus::Sources;
    let list = List::new(items)
        .block(block("Sources", sources_focused))
        .highlight_style(selected_style())
        .highlight_symbol("▶ ");
    let mut state =
        ListState::default().with_selected((!empty && sources_focused).then_some(cursor));
    f.render_stateful_widget(list, list_area, &mut state);
    let text = match &app.notice {
        Some(n) => Line::from(format!("⚠ {n}")).fg(Color::Yellow),
        None if empty => {
            Line::from("Aucun lecteur optique détecté (lancez avec --device pour une image ISO).")
        }
        None => Line::from("Insérez un disque puis appuyez sur Entrée."),
    };
    f.render_widget(
        Paragraph::new(text)
            .wrap(Wrap { trim: true })
            .block(block("État", false)),
        notice_area,
    );
}

fn draw_dvd(f: &mut Frame, area: Rect, v: &DvdView) {
    let [top, bottom] =
        Layout::vertical([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(area);
    let rows: Vec<Row> = v
        .titles
        .iter()
        .filter_map(|i| v.analysis.disc.title(*i))
        .map(|t| {
            let main = if Some(t.index) == v.analysis.selection.main {
                "★"
            } else {
                ""
            };
            Row::new(vec![
                Cell::from(format!("{main}{}", t.index)),
                Cell::from(format_duration(t.duration_secs)),
                Cell::from(t.chapters.to_string()),
                Cell::from(t.audio_streams.len().to_string()),
                Cell::from(t.subtitle_streams.len().to_string()),
                Cell::from(format!("{:.1} Go", t.size_bytes as f64 / 1e9)),
            ])
        })
        .collect();
    let name = v.analysis.display_name().unwrap_or_else(|| "DVD".into());
    let mut title = format!("{name} — titres");
    if v.analysis.selection.obfuscated {
        title.push_str(" (⚠ playlists obfusquées : ★ = choix automatique)");
    }
    let table = Table::new(
        rows,
        [
            Constraint::Length(5),
            Constraint::Length(9),
            Constraint::Length(5),
            Constraint::Length(6),
            Constraint::Length(6),
            Constraint::Length(9),
        ],
    )
    .header(Row::new(["N°", "Durée", "Chap", "Audio", "S-t", "Taille"]).bold())
    .row_highlight_style(selected_style())
    .highlight_symbol("▶ ")
    .block(block(&title, v.focus == DvdFocus::Titles));
    let mut state = TableState::default().with_selected(Some(v.cursor));
    f.render_stateful_widget(table, top, &mut state);

    let [left, right] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(bottom);
    let Some(t) = v.current() else { return };
    let audio: Vec<ListItem> = t
        .audio_streams
        .iter()
        .zip(&v.audio)
        .map(|(a, on)| {
            ListItem::new(format!(
                "[{}] {} {} {} can.",
                if *on { "x" } else { " " },
                a.language.as_deref().unwrap_or("??"),
                a.codec,
                a.channels
            ))
        })
        .collect();
    let subs: Vec<ListItem> = t
        .subtitle_streams
        .iter()
        .zip(&v.subs)
        .map(|(s, on)| {
            ListItem::new(format!(
                "[{}] {} {:?}",
                if *on { "x" } else { " " },
                s.language.as_deref().unwrap_or("??"),
                s.purpose
            ))
        })
        .collect();
    let mut a_state =
        ListState::default().with_selected((v.focus == DvdFocus::Audio).then_some(v.audio_cursor));
    let mut s_state = ListState::default()
        .with_selected((v.focus == DvdFocus::Subtitles).then_some(v.sub_cursor));
    f.render_stateful_widget(
        List::new(audio)
            .highlight_style(selected_style())
            .block(block("Pistes audio", v.focus == DvdFocus::Audio)),
        left,
        &mut a_state,
    );
    f.render_stateful_widget(
        List::new(subs)
            .highlight_style(selected_style())
            .block(block("Sous-titres", v.focus == DvdFocus::Subtitles)),
        right,
        &mut s_state,
    );
}

fn draw_cd(f: &mut Frame, area: Rect, v: &CdView) {
    let [head, list, edit] = Layout::vertical([
        Constraint::Length(4),
        Constraint::Min(3),
        Constraint::Length(if v.edit.is_some() { 3 } else { 0 }),
    ])
    .areas(area);
    let releases = v.analysis.releases.len();
    let mut lines = vec![
        Line::from(vec![
            Span::raw(&v.album.artist).bold(),
            Span::raw(" — "),
            Span::raw(&v.album.title),
        ]),
        Line::from(format!(
            "{}{} pistes, {} — {}",
            v.album.year.map(|y| format!("{y} · ")).unwrap_or_default(),
            v.tracks.len(),
            format_duration(v.analysis.toc.total_duration_secs()),
            v.analysis.musicbrainz_id
        ))
        .dim(),
    ];
    if releases > 1 {
        lines[1].push_span(Span::raw(format!(
            "   édition {}/{releases} (m pour changer)",
            v.release + 1
        )));
    }
    for w in &v.analysis.warnings {
        lines.push(Line::from(format!("⚠ {w}")).fg(Color::Yellow));
    }
    f.render_widget(Paragraph::new(lines).block(block("Album", false)), head);
    let items: Vec<ListItem> = v
        .tracks
        .iter()
        .zip(&v.selected)
        .map(|(n, on)| {
            let dur = v
                .analysis
                .toc
                .track(*n)
                .map(|t| format_duration(t.duration_secs()))
                .unwrap_or_default();
            let t = v.album.track(*n);
            let title = t
                .map(|t| t.title.clone())
                .unwrap_or_else(|| format!("Piste {n}"));
            let artist = t
                .and_then(|t| t.artist.clone())
                .map(|a| format!(" — {a}"))
                .unwrap_or_default();
            ListItem::new(format!(
                "[{}] {n:>2}  {dur:>7}  {title}{artist}",
                if *on { "x" } else { " " }
            ))
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(v.cursor));
    f.render_stateful_widget(
        List::new(items)
            .highlight_style(selected_style())
            .block(block("Pistes", true)),
        list,
        &mut state,
    );
    if let Some(e) = &v.edit {
        let label = match e.target {
            crate::app::EditTarget::TrackTitle(n) => format!("Titre de la piste {n}"),
            crate::app::EditTarget::AlbumTitle => "Titre de l'album".into(),
            crate::app::EditTarget::AlbumArtist => "Artiste".into(),
        };
        f.render_widget(
            Paragraph::new(format!("{}▏", e.buffer)).block(block(&label, true)),
            edit,
        );
    }
}

/// Largeur minimale du panneau de progression à côté du disque.
const PROGRESS_MIN_WIDTH: u16 = 40;

fn draw_progress(f: &mut Frame, area: Rect, app: &App, p: &ProgressView) {
    let area = match &p.disc {
        Some((map, read)) => {
            let avail = area.width.saturating_sub(PROGRESS_MIN_WIDTH + 2);
            match crate::disc::fit(map, avail, area.height.saturating_sub(2)) {
                Some((h, n)) => {
                    let w = h * crate::disc::CHAR_ASPECT * n as u16 + if n == 2 { 2 } else { 0 };
                    let [disc, rest] =
                        Layout::horizontal([Constraint::Length(w.max(44) + 4), Constraint::Min(0)])
                            .areas(area);
                    let title = match map.progress(*read).current {
                        Some(s) => format!(
                            "Disque — secteur {} / {}",
                            group(s),
                            group(map.total_sectors)
                        ),
                        None if *read >= 1.0 => "Disque — lecture terminée".into(),
                        None => "Disque".into(),
                    };
                    let b = block(&title, false);
                    let inner = b.inner(disc).inner(ratatui::layout::Margin::new(1, 0));
                    f.render_widget(b, disc);
                    crate::disc::render(map, *read, inner, f.buffer_mut(), ACCENT);
                    rest
                }
                None => area,
            }
        }
        None => area,
    };
    let area = with_mascot(f, area, app);
    let [stages, gauge, log] = Layout::vertical([
        Constraint::Length(p.stages.len() as u16 + 2),
        Constraint::Length(3),
        Constraint::Min(3),
    ])
    .areas(area);
    let lines: Vec<Line> = p
        .stages
        .iter()
        .map(|(s, st)| match st {
            StageState::Done => Line::from(format!(" ✓ {s}")).fg(Color::Green),
            StageState::Running => Line::from(format!(" ▶ {s}")).fg(ACCENT).bold(),
            StageState::Pending => Line::from(format!("   {s}")).dim(),
        })
        .collect();
    let elapsed = format_duration(p.started.elapsed().as_secs_f64());
    f.render_widget(
        Paragraph::new(lines).block(block(&format!("{} — {elapsed}", p.title), false)),
        stages,
    );
    let ratio = if p.total > 0 {
        (p.current as f64 / p.total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let eta = p
        .eta_secs()
        .map(|s| format!(" — reste {}", format_duration(s as f64)))
        .unwrap_or_default();
    let label = if p.cancelling {
        "annulation…".to_string()
    } else if p.total > 0 {
        format!("{:.0} % {}{eta}", ratio * 100.0, p.message)
    } else {
        p.message.clone()
    };
    f.render_widget(
        Gauge::default()
            .ratio(ratio)
            .label(label)
            .gauge_style(Style::default().fg(ACCENT))
            .block(block("Progression", true)),
        gauge,
    );
    let height = log.height.saturating_sub(2) as usize;
    let start = p.log.len().saturating_sub(height);
    let items: Vec<ListItem> = p.log[start..]
        .iter()
        .map(|l| ListItem::new(l.as_str()))
        .collect();
    f.render_widget(List::new(items).block(block("Journal", false)), log);
}

/// `1234567` → `1 234 567`.
fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

fn draw_done(
    f: &mut Frame,
    area: Rect,
    result: &Result<std::path::PathBuf, String>,
    log: &[String],
) {
    let mut lines = match result {
        Ok(p) => vec![
            Line::from("✓ Rip terminé").fg(Color::Green).bold(),
            Line::from(format!("  {}", p.display())),
        ],
        Err(e) => vec![
            Line::from("✗ Échec du rip").fg(Color::Red).bold(),
            Line::from(format!("  {e}")),
        ],
    };
    lines.push(Line::from(""));
    lines.extend(log.iter().map(|l| Line::from(l.as_str())));
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block("Résultat", true)),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Msg;
    use crate::app::tests::{app, cd_analysis, key};
    use crossterm::event::KeyCode;
    use discogre_core::{Analysis, ProgressEvent, Stage};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn render(app: &App) -> String {
        let mut t = Terminal::new(TestBackend::new(110, 30)).unwrap();
        t.draw(|f| draw(f, app)).unwrap();
        let buf = t.backend().buffer().clone();
        let mut s = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        s
    }

    #[test]
    fn renders_every_screen() {
        let mut a = app();
        let s = render(&a);
        assert!(
            s.contains("Sources") && s.contains("/dev/sr0") && s.contains("Lecteur"),
            "{s}"
        );
        a.notice = Some("aucun disque".into());
        assert!(render(&a).contains("aucun disque"));

        a.on_key(key(KeyCode::Enter));
        assert!(render(&a).contains("Analyse de /dev/sr0"));

        a.on_msg(Msg::Analysis(Ok(Analysis::Cd(cd_analysis()))));
        let s = render(&a);
        assert!(
            s.contains("Artiste inconnu") && s.contains("Piste 3") && s.contains("[x]"),
            "{s}"
        );
        a.on_key(key(KeyCode::Char('e')));
        assert!(render(&a).contains("Titre de la piste 1"));
        a.on_key(key(KeyCode::Esc));

        a.on_key(key(KeyCode::Enter));
        a.on_msg(Msg::Event(1, ProgressEvent::StageChanged(Stage::Extract)));
        a.on_msg(Msg::Event(
            1,
            ProgressEvent::Progress {
                current: 50,
                total: 100,
                message: "piste 2".into(),
            },
        ));
        a.on_msg(Msg::Event(
            1,
            ProgressEvent::Warning("secteur illisible".into()),
        ));
        let s = render(&a);
        assert!(
            s.contains("50 % piste 2")
                && s.contains("▶ Extraction")
                && s.contains("secteur illisible"),
            "{s}"
        );

        a.on_msg(Msg::Event(
            1,
            ProgressEvent::DiscMap(discogre_core::DiscMap {
                total_sectors: 2_000_000,
                layer_break: None,
                opposite_track_path: false,
                extents: vec![discogre_dvd::Extent {
                    first: 0,
                    last: 1_999_999,
                    duration_secs: 100.0,
                }],
            }),
        ));
        a.on_msg(Msg::Event(1, ProgressEvent::DiscRead(0.4)));
        let s = render(&a);
        assert!(
            s.contains("Disque — secteur 800") && s.contains("█") && s.contains("en lecture"),
            "{s}"
        );
        assert!(
            s.contains("50 % piste 2"),
            "progression toujours visible : {s}"
        );

        // Accueil pendant le rip : la liste des rips apparaît.
        a.on_key(key(KeyCode::Esc));
        let s = render(&a);
        assert!(
            s.contains("Rips")
                && s.contains("Extraction 50 %")
                && s.contains("lecture en cours")
                && s.contains("1 rip(s) en cours"),
            "{s}"
        );

        // L'ogre est dessiné à droite de l'accueil, et absent si désactivé.
        assert!(s.contains("▀") && s.contains("« "), "{s}");
        a.config.general.mascot = false;
        assert!(!render(&a).contains("▀"));
        a.config.general.mascot = true;

        a.on_msg(Msg::JobDone(1, Ok("/rips/Album".into())));
        let s = render(&a);
        assert!(s.contains("✓") && s.contains("/rips/Album"), "{s}");
        a.on_key(key(KeyCode::Enter));
        let s = render(&a);
        assert!(
            s.contains("Rip terminé") && s.contains("/rips/Album"),
            "{s}"
        );
    }
}
