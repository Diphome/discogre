mod pipeline;
mod error;

pub use error::CoreError;
pub use pipeline::{Pipeline, PipelineStage};

pub trait ProgressSink: Send + Sync {
    fn update(&self, event: ProgressEvent);
}

#[derive(Debug, Clone)]
pub enum ProgressEvent {
    StageChanged(PipelineStage),
    Progress { current: u64, total: u64, message: String },
    Finished { output_path: std::path::PathBuf },
    Error(String),
}
