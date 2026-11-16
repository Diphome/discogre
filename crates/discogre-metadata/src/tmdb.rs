use crate::{MetadataError, MovieMetadata};

pub struct TmdbClient {
    client: reqwest::Client,
    api_key: String,
    language: String,
}

impl TmdbClient {
    pub fn new(api_key: String, language: String) -> Result<Self, MetadataError> {
        if api_key.is_empty() {
            return Err(MetadataError::TmdbKeyMissing);
        }
        let client = reqwest::Client::new();
        Ok(Self { client, api_key, language })
    }

    pub async fn search_movie(&self, _query: &str) -> Result<Vec<MovieMetadata>, MetadataError> {
        todo!("Phase 2 : requête TMDb API /3/search/movie")
    }
}
