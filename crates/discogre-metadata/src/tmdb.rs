//! Client TMDb (API v3) : recherche de film et poster.

use crate::{MetadataError, MovieMetadata, http_client};
use serde::Deserialize;

const DEFAULT_BASE: &str = "https://api.themoviedb.org/3";
const IMAGE_BASE: &str = "https://image.tmdb.org/t/p/w780";
/// Nombre de résultats dont on vérifie la durée.
const CHECK_RESULTS: usize = 5;
/// Écart relatif de durée toléré entre le disque et TMDb.
const RUNTIME_TOLERANCE: f64 = 0.10;

pub struct TmdbClient {
    client: reqwest::blocking::Client,
    api_key: String,
    language: String,
    base: String,
    image_base: String,
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    results: Vec<SearchResult>,
}

#[derive(Deserialize)]
struct SearchResult {
    id: u64,
    title: Option<String>,
    original_title: Option<String>,
    release_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
}

#[derive(Deserialize)]
struct Details {
    runtime: Option<u32>,
    #[serde(default)]
    genres: Vec<Genre>,
}

#[derive(Deserialize)]
struct Genre {
    name: String,
}

impl TmdbClient {
    pub fn new(api_key: String, language: String) -> Result<Self, MetadataError> {
        if api_key.trim().is_empty() {
            return Err(MetadataError::TmdbKeyMissing);
        }
        Ok(Self {
            client: http_client()?,
            api_key: api_key.trim().to_string(),
            language,
            base: DEFAULT_BASE.into(),
            image_base: IMAGE_BASE.into(),
        })
    }

    /// Remplace les URL de base (tests).
    pub fn with_base_urls(mut self, api: &str, images: &str) -> Self {
        self.base = api.trim_end_matches('/').to_string();
        self.image_base = images.trim_end_matches('/').to_string();
        self
    }

    /// Jeton v4 (JWT) en en-tête Bearer, clé v3 en paramètre `api_key`.
    fn get(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<reqwest::blocking::Response, MetadataError> {
        let mut req = self
            .client
            .get(format!("{}{path}", self.base))
            .query(&[("language", self.language.as_str())])
            .query(query);
        if self.api_key.starts_with("eyJ") {
            req = req.bearer_auth(&self.api_key);
        } else {
            req = req.query(&[("api_key", self.api_key.as_str())]);
        }
        let resp = req.send()?;
        match resp.status().as_u16() {
            200..=299 => Ok(resp),
            401 => Err(MetadataError::TmdbKeyRejected),
            404 => Err(MetadataError::NotFound),
            s => Err(MetadataError::Network(format!("HTTP {s}"))),
        }
    }

    /// Cherche `query` ; si `runtime_secs` est fourni, retient le premier
    /// résultat dont la durée est cohérente (±10 %).
    pub fn find_movie(
        &self,
        query: &str,
        runtime_secs: Option<f64>,
    ) -> Result<Option<MovieMetadata>, MetadataError> {
        let search: SearchResponse = self
            .get(
                "/search/movie",
                &[("query", query), ("include_adult", "false")],
            )?
            .json()
            .map_err(|e| MetadataError::Parse(e.to_string()))?;
        for r in search.results.into_iter().take(CHECK_RESULTS) {
            let details: Details = self
                .get(&format!("/movie/{}", r.id), &[])?
                .json()
                .map_err(|e| MetadataError::Parse(e.to_string()))?;
            let runtime_ok = match (runtime_secs, details.runtime) {
                (None, _) => true,
                (Some(expected), Some(min)) if min > 0 && expected > 0.0 => {
                    ((min as f64 * 60.0) - expected).abs() / expected <= RUNTIME_TOLERANCE
                }
                _ => false,
            };
            if !runtime_ok {
                continue;
            }
            return Ok(Some(MovieMetadata {
                title: r
                    .title
                    .clone()
                    .or(r.original_title.clone())
                    .unwrap_or_default(),
                original_title: r.original_title,
                year: r
                    .release_date
                    .as_deref()
                    .and_then(|d| d.get(..4))
                    .and_then(|y| y.parse().ok()),
                overview: r.overview.filter(|o| !o.is_empty()),
                genres: details.genres.into_iter().map(|g| g.name).collect(),
                poster_path: r.poster_path,
                tmdb_id: Some(r.id),
                runtime_min: details.runtime,
            }));
        }
        Ok(None)
    }

    /// Télécharge le poster (JPEG).
    pub fn fetch_poster(&self, movie: &MovieMetadata) -> Result<Vec<u8>, MetadataError> {
        let path = movie
            .poster_path
            .as_deref()
            .ok_or(MetadataError::NotFound)?;
        let resp = self
            .client
            .get(format!("{}{path}", self.image_base))
            .send()?;
        if !resp.status().is_success() {
            return Err(MetadataError::NotFound);
        }
        Ok(resp.bytes()?.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testserver::{Route, serve};

    fn routes() -> Vec<Route> {
        vec![
            Route {
                prefix: "/search/movie",
                status: 200,
                body: br#"{"results":[
                    {"id":1,"title":"Alien (court)","release_date":"1980-01-01"},
                    {"id":348,"title":"Alien, le 8e passager","original_title":"Alien","release_date":"1979-05-25","overview":"Un vaisseau...","poster_path":"/p.jpg"}
                ]}"#.to_vec(),
            },
            Route { prefix: "/movie/1?", status: 200, body: br#"{"runtime":12}"#.to_vec() },
            Route { prefix: "/movie/348?", status: 200, body: br#"{"runtime":117,"genres":[{"name":"Horreur"}]}"#.to_vec() },
            Route { prefix: "/img/p.jpg", status: 200, body: b"\xFF\xD8JPEG".to_vec() },
        ]
    }

    fn client(base: &str) -> TmdbClient {
        TmdbClient::new("abc123".into(), "fr-FR".into())
            .unwrap()
            .with_base_urls(base, &format!("{base}/img"))
    }

    #[test]
    fn finds_movie_matching_runtime_and_fetches_poster() {
        let srv = serve(routes());
        let c = client(&srv.base);
        let m = c.find_movie("Alien", Some(116.0 * 60.0)).unwrap().unwrap();
        assert_eq!(m.title, "Alien, le 8e passager");
        assert_eq!(m.year, Some(1979));
        assert_eq!(m.genres, ["Horreur"]);
        assert_eq!(m.runtime_min, Some(117));
        assert_eq!(c.fetch_poster(&m).unwrap(), b"\xFF\xD8JPEG");
        let reqs = srv.requests.lock().unwrap();
        assert!(
            reqs[0].contains("api_key=abc123") && reqs[0].contains("language=fr-FR"),
            "{}",
            reqs[0]
        );
    }

    #[test]
    fn no_runtime_constraint_takes_first() {
        let srv = serve(routes());
        let m = client(&srv.base)
            .find_movie("Alien", None)
            .unwrap()
            .unwrap();
        assert_eq!(m.tmdb_id, Some(1));
    }

    #[test]
    fn no_match_returns_none() {
        let srv = serve(routes());
        assert!(
            client(&srv.base)
                .find_movie("Alien", Some(30.0 * 60.0))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn rejected_key_and_bearer_token() {
        let srv = serve(vec![Route {
            prefix: "/search",
            status: 401,
            body: b"{}".to_vec(),
        }]);
        let c = TmdbClient::new("eyJtoken".into(), "fr-FR".into())
            .unwrap()
            .with_base_urls(&srv.base, &srv.base);
        assert!(matches!(
            c.find_movie("x", None),
            Err(MetadataError::TmdbKeyRejected)
        ));
        let reqs = srv.requests.lock().unwrap();
        assert!(
            reqs[0]
                .to_lowercase()
                .contains("authorization: bearer eyjtoken")
        );
        assert!(!reqs[0].contains("api_key"));
    }

    #[test]
    fn empty_key_is_rejected() {
        assert!(matches!(
            TmdbClient::new(" ".into(), "fr".into()),
            Err(MetadataError::TmdbKeyMissing)
        ));
    }
}
