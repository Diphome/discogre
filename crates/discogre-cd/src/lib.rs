//! CD audio : TOC, identifiants de disque, extraction via cd-paranoia.

mod device;
pub mod extract;
pub mod toc;
pub mod wav;

pub use device::read_toc;
pub use extract::{ExtractReport, Paranoia, extract_track};
pub use toc::{Toc, Track};

#[derive(Debug, thiserror::Error)]
pub enum CdError {
    #[error("impossible de lire le CD : {0}")]
    Open(String),
    #[error("pas de piste audio sur ce disque")]
    NotAudioCd,
    #[error("erreur de lecture de la piste {track} : {message}")]
    ReadError { track: u32, message: String },
    #[error("{0} introuvable — installez cd-paranoia (lancez `discogre doctor`)")]
    ToolMissing(String),
    #[error("opération annulée")]
    Cancelled,
}
