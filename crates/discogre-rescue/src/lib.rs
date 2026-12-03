use std::path::{Path, PathBuf};

/// Session de récupération ddrescue (prévu après la V1).
#[derive(Debug)]
#[allow(dead_code)]
pub struct RescueSession {
    device: PathBuf,
    output: PathBuf,
}

impl RescueSession {
    pub fn new(device: &Path, output: &Path) -> Self {
        Self {
            device: device.to_path_buf(),
            output: output.to_path_buf(),
        }
    }

    pub fn run(&self) -> Result<PathBuf, RescueError> {
        Err(RescueError::Failed(
            "ddrescue non encore intégré (prévu après la V1)".into(),
        ))
    }
}

#[derive(Debug, Clone)]
pub struct RescueProgress {
    pub bytes_rescued: u64,
    pub bytes_total: u64,
    pub error_sectors: u64,
    pub pass: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum RescueError {
    #[error("ddrescue introuvable — installez GNU ddrescue")]
    DdrescueNotFound,
    #[error("échec de la récupération : {0}")]
    Failed(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
