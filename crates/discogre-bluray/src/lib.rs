use std::path::Path;

#[derive(Debug, Clone)]
pub struct BlurayDisc {
    pub volume_label: String,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Clone)]
pub struct Playlist {
    pub index: u32,
    pub duration_secs: u64,
    pub video_codec: VideoCodec,
    pub resolution: (u32, u32),
    pub audio_streams: Vec<BdAudioStream>,
    pub subtitle_streams: Vec<BdSubtitleStream>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodec {
    H264,
    H265,
    Vc1,
    Mpeg2,
}

#[derive(Debug, Clone)]
pub struct BdAudioStream {
    pub index: u32,
    pub language: Option<String>,
    pub codec: BdAudioCodec,
    pub channels: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BdAudioCodec {
    TrueHd,
    DtsHdMa,
    Ac3,
    Dts,
    Lpcm,
}

#[derive(Debug, Clone)]
pub struct BdSubtitleStream {
    pub index: u32,
    pub language: Option<String>,
}

impl BlurayDisc {
    pub fn open(_device: &Path) -> Result<Self, BlurayError> {
        Err(BlurayError::Open(
            "support Blu-ray non encore implémenté (prévu après la V1)".into(),
        ))
    }

    pub fn main_playlist(&self) -> Option<&Playlist> {
        self.playlists.iter().max_by_key(|p| p.duration_secs)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BlurayError {
    #[error("impossible d'ouvrir le Blu-ray : {0}")]
    Open(String),
    #[error("structure BDMV invalide")]
    NoBdmv,
    #[error("clé AACS manquante — placez votre KEYDB.cfg dans ~/.config/aacs/")]
    AacsKeyMissing,
}
