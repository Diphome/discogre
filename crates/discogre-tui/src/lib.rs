//! Interface TUI : boucle d'événements, threads d'analyse et de rip.

pub mod app;
mod disc;
mod ui;

pub use app::App;

use app::{Action, Msg};
use crossterm::event::{self, Event, KeyEventKind};
use discogre_config::Config;
use discogre_core::{CancelToken, ProgressEvent, ProgressSink, run_job};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

struct ChanSink(Sender<Msg>);

impl ProgressSink for ChanSink {
    fn update(&self, event: ProgressEvent) {
        let _ = self.0.send(Msg::Event(event));
    }
}

/// Redirige stderr (bibliothèques C, journaux) vers un fichier pendant la
/// session : toute écriture directe sur le terminal corromprait l'affichage.
struct StderrRedirect {
    saved: Option<std::os::fd::OwnedFd>,
}

impl StderrRedirect {
    fn to(path: &std::path::Path) -> Self {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        let saved = (|| {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).ok()?;
            }
            let log = std::fs::File::create(path).ok()?;
            let saved = nix::unistd::dup(2).ok()?;
            nix::unistd::dup2(log.as_raw_fd(), 2).ok()?;
            // SAFETY: `saved` vient de dup() et n'est possédé par personne d'autre.
            Some(unsafe { OwnedFd::from_raw_fd(saved) })
        })();
        Self { saved }
    }
}

impl Drop for StderrRedirect {
    fn drop(&mut self) {
        use std::os::fd::AsRawFd;
        if let Some(fd) = &self.saved {
            let _ = nix::unistd::dup2(fd.as_raw_fd(), 2);
        }
    }
}

/// Lance la TUI jusqu'à ce que l'utilisateur quitte. Les messages d'erreur
/// des outils sont écrits dans `<temp_dir>/tui.log`.
pub fn run(config: Config, device: PathBuf) -> anyhow::Result<()> {
    let log_path = config.general.temp_dir.join("tui.log");
    // `init` installe un hook de panique qui restaure le terminal.
    let mut terminal = ratatui::init();
    let redirect = StderrRedirect::to(&log_path);
    let result = event_loop(&mut terminal, config, device);
    drop(redirect);
    ratatui::restore();
    result
}

fn event_loop(
    terminal: &mut ratatui::DefaultTerminal,
    config: Config,
    device: PathBuf,
) -> anyhow::Result<()> {
    let (tx, rx) = mpsc::channel::<Msg>();
    let mut app = App::new(config, device);
    app.set_drives(discogre_detect::OpticalDrive::scan());
    let mut cancel: Option<CancelToken> = None;

    while app.running {
        terminal.draw(|f| ui::draw(f, &app))?;
        if event::poll(Duration::from_millis(150))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => {
                    if let Some(action) = app.on_key(k) {
                        match action {
                            Action::Quit => {
                                if let Some(c) = &cancel {
                                    c.cancel();
                                }
                            }
                            Action::RefreshDrives => {
                                app.set_drives(discogre_detect::OpticalDrive::scan())
                            }
                            Action::Cancel => {
                                if let Some(c) = &cancel {
                                    c.cancel();
                                }
                            }
                            Action::Analyze(path) => {
                                let tx = tx.clone();
                                let config = app.config.clone();
                                std::thread::spawn(move || {
                                    let r = discogre_core::analyze(&path, &config)
                                        .map_err(|e| e.to_string());
                                    let _ = tx.send(Msg::Analysis(r));
                                });
                            }
                            Action::StartDvd(job) => {
                                let token = CancelToken::new();
                                cancel = Some(token.clone());
                                let tx = tx.clone();
                                std::thread::spawn(move || {
                                    let sink = ChanSink(tx.clone());
                                    let r = run_job(
                                        &job.config.general.temp_dir,
                                        &sink,
                                        &token,
                                        |ctx, work| discogre_core::dvd::rip_dvd(&job, ctx, work),
                                    );
                                    let _ = tx.send(Msg::JobDone(r.map_err(|e| e.to_string())));
                                });
                            }
                            Action::StartCd(job) => {
                                let token = CancelToken::new();
                                cancel = Some(token.clone());
                                let tx = tx.clone();
                                std::thread::spawn(move || {
                                    let sink = ChanSink(tx.clone());
                                    let r = run_job(
                                        &job.config.general.temp_dir,
                                        &sink,
                                        &token,
                                        |ctx, work| discogre_core::cd::rip_cd(&job, ctx, work),
                                    );
                                    let _ = tx.send(Msg::JobDone(r.map_err(|e| e.to_string())));
                                });
                            }
                        }
                    }
                }
                // Redimensionnement : le prochain tour redessine.
                _ => {}
            }
        }
        while let Ok(msg) = rx.try_recv() {
            if matches!(msg, Msg::JobDone(_)) {
                cancel = None;
            }
            app.on_msg(msg);
        }
    }
    // Quitter pendant un rip : laisser le temps aux processus enfants de s'arrêter.
    if cancel.is_some() {
        let _ = rx.recv_timeout(Duration::from_secs(10));
    }
    Ok(())
}
