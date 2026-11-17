//! Exécution d'un rip : contexte d'événements, dossier temporaire et
//! traitement uniforme du succès, de l'échec et de l'annulation.

use crate::{CancelToken, CoreError, ProgressEvent, ProgressSink, Stage, WorkDir};
use std::path::{Path, PathBuf};

/// Contexte passé aux étapes d'un rip.
pub struct Ctx<'a> {
    pub sink: &'a dyn ProgressSink,
    pub cancel: &'a CancelToken,
}

impl Ctx<'_> {
    pub fn stage(&self, s: Stage) {
        tracing::debug!("étape : {s}");
        self.sink.update(ProgressEvent::StageChanged(s));
    }

    pub fn progress(&self, current: u64, total: u64, message: impl Into<String>) {
        self.sink.update(ProgressEvent::Progress {
            current,
            total,
            message: message.into(),
        });
    }

    pub fn disc_map(&self, map: crate::DiscMap) {
        self.sink.update(ProgressEvent::DiscMap(map));
    }

    pub fn disc_read(&self, fraction: f64) {
        self.sink.update(ProgressEvent::DiscRead(fraction));
    }

    pub fn drive_released(&self) {
        self.sink.update(ProgressEvent::DriveReleased);
    }

    pub fn warn(&self, msg: impl Into<String>) {
        let msg = msg.into();
        tracing::debug!("avertissement : {msg}");
        self.sink.update(ProgressEvent::Warning(msg));
    }

    pub fn log(&self, msg: impl Into<String>) {
        let msg = msg.into();
        tracing::debug!("{msg}");
        self.sink.update(ProgressEvent::Log(msg));
    }

    pub fn check_cancel(&self) -> Result<(), CoreError> {
        if self.cancel.is_cancelled() {
            Err(CoreError::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// Lance `job` dans un dossier temporaire créé sous `temp_root`.
///
/// - succès : dossier supprimé, `Finished` puis `StageChanged(Done)` émis ;
/// - échec ou annulation : dossier conservé et signalé, `Error` émis.
pub fn run_job<F>(
    temp_root: &Path,
    sink: &dyn ProgressSink,
    cancel: &CancelToken,
    job: F,
) -> Result<PathBuf, CoreError>
where
    F: FnOnce(&Ctx, &mut WorkDir) -> Result<PathBuf, CoreError>,
{
    let ctx = Ctx { sink, cancel };
    let mut work = WorkDir::create(temp_root)?;
    let result = ctx.check_cancel().and_then(|_| job(&ctx, &mut work));
    match &result {
        Ok(out) => {
            sink.update(ProgressEvent::Finished {
                output_path: out.clone(),
            });
            sink.update(ProgressEvent::StageChanged(Stage::Done));
        }
        Err(e) => {
            work.persist();
            ctx.log(format!(
                "fichiers temporaires conservés : {}",
                work.path().display()
            ));
            sink.update(ProgressEvent::Error(e.to_string()));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FnSink;
    use std::sync::Mutex;

    fn temp_root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("discogre-pipe-{tag}-{}", std::process::id()))
    }

    type Events = std::sync::Arc<Mutex<Vec<ProgressEvent>>>;

    fn collect() -> (FnSink<impl Fn(ProgressEvent) + Send + Sync>, Events) {
        let events = std::sync::Arc::new(Mutex::new(Vec::new()));
        let e2 = events.clone();
        (FnSink(move |e| e2.lock().unwrap().push(e)), events)
    }

    #[test]
    fn success_cleans_up_and_reports_stages_in_order() {
        let root = temp_root("ok");
        let (sink, events) = collect();
        let mut seen_dir = PathBuf::new();
        let out = run_job(&root, &sink, &CancelToken::new(), |ctx, work| {
            seen_dir = work.path().to_path_buf();
            std::fs::write(work.join("x"), b"data")?;
            for s in [Stage::Analyze, Stage::Extract, Stage::Encode] {
                ctx.stage(s);
            }
            Ok(PathBuf::from("/out/film.mkv"))
        })
        .unwrap();
        assert_eq!(out, Path::new("/out/film.mkv"));
        assert!(!seen_dir.exists(), "temporaire supprimé");
        let stages: Vec<Stage> = events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                ProgressEvent::StageChanged(s) => Some(*s),
                _ => None,
            })
            .collect();
        assert_eq!(
            stages,
            [Stage::Analyze, Stage::Extract, Stage::Encode, Stage::Done]
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn failure_keeps_workdir() {
        let root = temp_root("err");
        let (sink, events) = collect();
        let mut seen_dir = PathBuf::new();
        let err = run_job(&root, &sink, &CancelToken::new(), |_, work| {
            seen_dir = work.path().to_path_buf();
            Err(CoreError::Encoding("boom".into()))
        })
        .unwrap_err();
        assert!(matches!(err, CoreError::Encoding(_)));
        assert!(seen_dir.exists(), "temporaire conservé");
        assert!(
            events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, ProgressEvent::Error(_)))
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancelled_before_start_never_runs_job() {
        let root = temp_root("cancel");
        let (sink, _) = collect();
        let token = CancelToken::new();
        token.cancel();
        let mut ran = false;
        let err = run_job(&root, &sink, &token, |_, _| {
            ran = true;
            Ok(PathBuf::new())
        })
        .unwrap_err();
        assert!(matches!(err, CoreError::Cancelled));
        assert!(!ran);
        std::fs::remove_dir_all(root).unwrap();
    }
}
