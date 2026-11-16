pub mod title;

use std::path::Path;

#[derive(Debug, Clone)]
pub struct DvdDisc {
    pub volume_label: String,
    pub titles: Vec<title::DvdTitle>,
}

impl DvdDisc {
    pub fn open(_device: &Path) -> Result<Self, DvdError> {
        todo!("Phase 2 : parsing IFO via libdvdread")
    }

    pub fn main_title(&self) -> Option<&title::DvdTitle> {
        self.titles.iter().max_by_key(|t| t.duration_secs)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DvdError {
    #[error("impossible d'ouvrir le DVD : {0}")]
    Open(String),
    #[error("structure DVD invalide : VIDEO_TS introuvable")]
    NoVideoTs,
    #[error("playlists obfusquées détectées — {count} titres de durée similaire")]
    ObfuscatedPlaylists { count: usize },
}
