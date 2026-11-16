pub mod extract;
pub mod toc;

pub use toc::{Toc, Track};

#[derive(Debug, thiserror::Error)]
pub enum CdError {
    #[error("impossible d'ouvrir le lecteur CD : {0}")]
    Open(String),
    #[error("pas de CD audio dans le lecteur")]
    NotAudioCd,
    #[error("erreur de lecture piste {track} secteur {sector} : {message}")]
    ReadError {
        track: u32,
        sector: u64,
        message: String,
    },
    #[error("trop d'erreurs C2 sur la piste {track} ({count} secteurs)")]
    TooManyErrors { track: u32, count: u32 },
}
