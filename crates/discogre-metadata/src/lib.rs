//! Métadonnées en ligne : TMDb (films), MusicBrainz et Cover Art Archive (CD).

pub mod label;
#[cfg(test)]
pub(crate) mod testserver;
pub mod tmdb;

pub use label::clean_volume_label;

use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct AlbumMetadata {
    pub title: String,
    pub artist: String,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub label: Option<String>,
    pub tracks: Vec<TrackMetadata>,
    pub musicbrainz_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrackMetadata {
    pub number: u32,
    pub title: String,
    pub artist: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MovieMetadata {
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<u16>,
    pub overview: Option<String>,
    pub genres: Vec<String>,
    pub poster_path: Option<String>,
    pub tmdb_id: Option<u64>,
    pub runtime_min: Option<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum MetadataError {
    #[error("aucun résultat trouvé")]
    NotFound,
    #[error("erreur réseau : {0}")]
    Network(String),
    #[error("clé API TMDb manquante — configurez metadata.tmdb_api_key dans config.toml")]
    TmdbKeyMissing,
    #[error("clé API TMDb refusée (HTTP 401)")]
    TmdbKeyRejected,
    #[error("réponse inattendue : {0}")]
    Parse(String),
}

impl From<reqwest::Error> for MetadataError {
    fn from(e: reqwest::Error) -> Self {
        Self::Network(e.to_string())
    }
}

/// User-Agent identifiant l'application (exigé par MusicBrainz).
pub const USER_AGENT: &str = concat!(
    "discogre/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/lionrayonnant/discogre)"
);

pub(crate) fn http_client() -> Result<reqwest::blocking::Client, MetadataError> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(Into::into)
}
