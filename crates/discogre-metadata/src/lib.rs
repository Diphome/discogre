//! Métadonnées en ligne : TMDb (films), MusicBrainz et Cover Art Archive (CD).

pub mod cover;
pub mod label;
pub mod musicbrainz;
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
    /// Date complète (`AAAA-MM-JJ` ou partielle).
    pub date: Option<String>,
    pub genre: Option<String>,
    pub label: Option<String>,
    pub country: Option<String>,
    pub disc_number: u32,
    pub disc_total: u32,
    pub tracks: Vec<TrackMetadata>,
    pub musicbrainz_id: Option<String>,
    pub musicbrainz_artist_id: Option<String>,
}

impl AlbumMetadata {
    /// Métadonnées par défaut d'un disque inconnu.
    pub fn unknown(track_numbers: &[u32]) -> Self {
        Self {
            title: "Album inconnu".into(),
            artist: "Artiste inconnu".into(),
            year: None,
            date: None,
            genre: None,
            label: None,
            country: None,
            disc_number: 1,
            disc_total: 1,
            tracks: track_numbers
                .iter()
                .map(|&n| TrackMetadata {
                    number: n,
                    title: format!("Piste {n}"),
                    artist: None,
                    duration_ms: None,
                    musicbrainz_track_id: None,
                    musicbrainz_recording_id: None,
                })
                .collect(),
            musicbrainz_id: None,
            musicbrainz_artist_id: None,
        }
    }

    pub fn track(&self, number: u32) -> Option<&TrackMetadata> {
        self.tracks.iter().find(|t| t.number == number)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TrackMetadata {
    pub number: u32,
    pub title: String,
    /// Artiste de la piste s'il diffère de celui de l'album.
    pub artist: Option<String>,
    pub duration_ms: Option<u64>,
    pub musicbrainz_track_id: Option<String>,
    pub musicbrainz_recording_id: Option<String>,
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
