//! Orchestration des rips : événements de progression, annulation,
//! dossiers temporaires et pipelines DVD/CD.

mod analyze;
pub mod cd;
pub mod deliver;
pub mod disc_map;
pub mod dvd;
mod error;
pub mod lang;
pub mod naming;
mod pipeline;
pub mod space;
mod workdir;

use std::path::PathBuf;

pub use analyze::{Analysis, analyze};
pub use disc_map::{DiscMap, DiscProgress};
pub use discogre_process::CancelToken;
pub use error::CoreError;
pub use pipeline::{Ctx, run_job};
pub use workdir::WorkDir;

pub type Result<T, E = CoreError> = std::result::Result<T, E>;

/// Étapes d'un rip, dans l'ordre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Stage {
    Detect,
    Analyze,
    Metadata,
    Extract,
    Encode,
    Tag,
    Verify,
    Done,
}

impl std::fmt::Display for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Detect => "Détection",
            Self::Analyze => "Analyse",
            Self::Metadata => "Métadonnées",
            Self::Extract => "Extraction",
            Self::Encode => "Encodage",
            Self::Tag => "Tags",
            Self::Verify => "Vérification",
            Self::Done => "Terminé",
        })
    }
}

#[derive(Debug, Clone)]
pub enum ProgressEvent {
    StageChanged(Stage),
    /// `total == 0` : progression indéterminée.
    Progress {
        current: u64,
        total: u64,
        message: String,
    },
    Warning(String),
    Log(String),
    /// Carte des secteurs du titre, envoyée avant l'extraction.
    DiscMap(DiscMap),
    /// Avancement de la lecture du disque (0…1 du titre).
    DiscRead(f64),
    Finished {
        output_path: PathBuf,
    },
    Error(String),
}

/// Destinataire des événements (CLI, TUI…).
pub trait ProgressSink: Send + Sync {
    fn update(&self, event: ProgressEvent);
}

impl ProgressSink for std::sync::mpsc::Sender<ProgressEvent> {
    fn update(&self, event: ProgressEvent) {
        let _ = self.send(event);
    }
}

/// Adaptateur pour une closure.
pub struct FnSink<F>(pub F);

impl<F: Fn(ProgressEvent) + Send + Sync> ProgressSink for FnSink<F> {
    fn update(&self, event: ProgressEvent) {
        (self.0)(event)
    }
}
