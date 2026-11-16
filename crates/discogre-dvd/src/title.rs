#[derive(Debug, Clone)]
pub struct DvdTitle {
    pub index: u32,
    pub duration_secs: u64,
    pub chapters: u32,
    pub resolution: Resolution,
    pub audio_streams: Vec<AudioStream>,
    pub subtitle_streams: Vec<SubtitleStream>,
    pub is_interlaced: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub standard: VideoStandard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoStandard {
    Pal,
    Ntsc,
}

#[derive(Debug, Clone)]
pub struct AudioStream {
    pub index: u32,
    pub language: Option<String>,
    pub codec: AudioCodec,
    pub channels: u32,
    pub bitrate_kbps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCodec {
    Ac3,
    Dts,
    Lpcm,
    Mp2,
}

#[derive(Debug, Clone)]
pub struct SubtitleStream {
    pub index: u32,
    pub language: Option<String>,
}
