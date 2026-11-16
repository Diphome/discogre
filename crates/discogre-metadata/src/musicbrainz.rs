use crate::{AlbumMetadata, MetadataError};

pub struct MusicBrainzClient {
    client: reqwest::Client,
}

impl MusicBrainzClient {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("discogre/0.1.0 (https://github.com/TODO/discogre)")
            .build()
            .expect("HTTP client build");
        Self { client }
    }

    pub async fn lookup_disc_id(&self, _disc_id: &str) -> Result<AlbumMetadata, MetadataError> {
        todo!("Phase 1 : requête MusicBrainz API /ws/2/discid/")
    }
}
