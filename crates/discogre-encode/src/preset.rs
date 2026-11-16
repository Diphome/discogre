use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub video_codec: VideoCodecChoice,
    pub crf: u8,
    pub speed: String,
    pub ten_bit: bool,
    pub audio: AudioPreset,
    pub container: Container,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum VideoCodecChoice {
    H264,
    H265,
    Av1,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioPreset {
    pub passthrough: bool,
    pub transcode_codec: String,
    pub transcode_bitrate_kbps: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Container {
    Mkv,
    Mp4,
}
