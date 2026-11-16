use std::path::{Path, PathBuf};
use crate::{EncodeError, EncodeProgress, Encoder, MediaInfo, Preset};

pub struct FfmpegEncoder;

impl Encoder for FfmpegEncoder {
    fn encode(
        &self,
        _input: &Path,
        _preset: &Preset,
        _progress: &dyn Fn(EncodeProgress),
    ) -> Result<PathBuf, EncodeError> {
        todo!("Phase 1 : pilotage ffmpeg CLI pour FLAC ; Phase 2 : vidéo")
    }

    fn probe(&self, _input: &Path) -> Result<MediaInfo, EncodeError> {
        todo!("Phase 1 : ffprobe")
    }
}
