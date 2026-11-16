pub mod musicbrainz;
pub mod tmdb;
pub mod cover;

#[derive(Debug, Clone)]
pub struct AlbumMetadata {
    pub title: String,
    pub artist: String,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub label: Option<String>,
    pub tracks: Vec<TrackMetadata>,
    pub cover_art: Option<Vec<u8>>,
    pub musicbrainz_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TrackMetadata {
    pub number: u32,
    pub title: String,
    pub artist: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct MovieMetadata {
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<u16>,
    pub overview: Option<String>,
    pub genres: Vec<String>,
    pub poster: Option<Vec<u8>>,
    pub tmdb_id: Option<u64>,
}

#[derive(Debug, thiserror::Error)]
pub enum MetadataError {
    #[error("aucun résultat trouvé")]
    NotFound,
    #[error("erreur réseau : {0}")]
    Network(String),
    #[error("clé API TMDb manquante — configurez tmdb_api_key dans config.toml")]
    TmdbKeyMissing,
    #[error(transparent)]
    Reqwest(#[from] reqwest::Error),
}
