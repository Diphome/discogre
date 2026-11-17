//! Affichage de la progression avec indicatif.

use discogre_core::{ProgressEvent, ProgressSink, Stage};
use indicatif::{ProgressBar, ProgressStyle};
use std::sync::Mutex;
use std::time::Duration;

#[expect(dead_code, reason = "branché sur `rip` en v0.2")]
pub struct CliSink {
    bar: ProgressBar,
    stage: Mutex<Option<Stage>>,
    verbose: bool,
}

#[expect(dead_code, reason = "branché sur `rip` en v0.2")]
impl CliSink {
    pub fn new(verbose: bool) -> Self {
        let bar = ProgressBar::new_spinner();
        bar.enable_steady_tick(Duration::from_millis(120));
        Self {
            bar,
            stage: Mutex::new(None),
            verbose,
        }
    }

    fn bar_style() -> ProgressStyle {
        ProgressStyle::with_template(
            "{prefix:>13.bold.cyan} [{bar:30.green/white}] {percent:>3}% {msg} (reste {eta})",
        )
        .unwrap_or_else(|_| ProgressStyle::default_bar())
        .progress_chars("=> ")
    }

    fn spinner_style() -> ProgressStyle {
        ProgressStyle::with_template("{prefix:>13.bold.cyan} {spinner} {msg}")
            .unwrap_or_else(|_| ProgressStyle::default_spinner())
    }

    pub fn finish(&self) {
        self.bar.finish_and_clear();
    }
}

impl ProgressSink for CliSink {
    fn update(&self, event: ProgressEvent) {
        match event {
            ProgressEvent::StageChanged(s) => {
                let mut cur = self.stage.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(prev) = *cur {
                    if prev != s {
                        self.bar.println(format!("{:>13} ✓", prev.to_string()));
                    }
                }
                *cur = Some(s);
                if s == Stage::Done {
                    self.bar.finish_and_clear();
                    return;
                }
                self.bar.set_prefix(s.to_string());
                self.bar.set_style(Self::spinner_style());
                self.bar.set_length(0);
                self.bar.set_position(0);
                self.bar.reset_eta();
                self.bar.set_message("");
            }
            ProgressEvent::Progress {
                current,
                total,
                message,
            } => {
                if total > 0 {
                    if self.bar.length() != Some(total) {
                        self.bar.set_style(Self::bar_style());
                        self.bar.set_length(total);
                    }
                    self.bar.set_position(current.min(total));
                }
                self.bar.set_message(message);
            }
            ProgressEvent::Warning(w) => self.bar.println(format!("  ⚠ {w}")),
            ProgressEvent::Log(l) => {
                if self.verbose {
                    self.bar.println(format!("    {l}"));
                }
            }
            ProgressEvent::Finished { output_path } => {
                self.bar.println(format!("  → {}", output_path.display()));
            }
            ProgressEvent::Error(e) => self.bar.println(format!("  ✗ {e}")),
        }
    }
}
