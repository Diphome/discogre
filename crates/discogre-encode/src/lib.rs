pub mod preset;
pub mod ffmpeg;

use std::path::{Path, PathBuf};

pub use preset::Preset;

pub trait Encoder {
    fn encode(
        &self,
        input: &Path,
        preset: &Preset,
        progress: &dyn Fn(EncodeProgress),
    ) -> Result<PathBuf, EncodeError>;

    fn probe(&self, input: &Path) -> Result<MediaInfo, EncodeError>;
}

#[derive(Debug, Clone)]
pub struct EncodeProgress {
    pub frame: u64,
    pub total_frames: u64,
    pub fps: f64,
    pub bitrate_kbps: u32,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub duration_secs: f64,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub is_interlaced: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum EncodeError {
    #[error("ffmpeg introuvable — installez ffmpeg >= 9.0")]
    FfmpegNotFound,
    #[error("échec de l'encodage : {0}")]
    Failed(String),
    #[error("codec non supporté : {0}")]
    UnsupportedCodec(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
