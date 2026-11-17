//! Client MusicBrainz (API JSON v2) : recherche par identifiant de disque.

use crate::{AlbumMetadata, MetadataError, TrackMetadata, http_client};
use serde::Deserialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const DEFAULT_BASE: &str = "https://musicbrainz.org/ws/2";
/// Règle d'usage MusicBrainz : au plus une requête par seconde.
const MIN_INTERVAL: Duration = Duration::from_secs(1);
static LAST_REQUEST: Mutex<Option<Instant>> = Mutex::new(None);

fn throttle() {
    let mut last = LAST_REQUEST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *last {
        let elapsed = t.elapsed();
        if elapsed < MIN_INTERVAL {
            std::thread::sleep(MIN_INTERVAL - elapsed);
        }
    }
    *last = Some(Instant::now());
}

pub struct MusicBrainzClient {
    client: reqwest::blocking::Client,
    base: String,
}

#[derive(Deserialize)]
struct DiscIdResponse {
    #[serde(default)]
    releases: Vec<Release>,
}

#[derive(Deserialize)]
struct ArtistCredit {
    name: String,
    #[serde(default)]
    joinphrase: String,
    artist: Option<Artist>,
}

#[derive(Deserialize)]
struct Artist {
    id: String,
}

#[derive(Deserialize)]
struct Release {
    id: String,
    title: String,
    date: Option<String>,
    country: Option<String>,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<ArtistCredit>,
    #[serde(rename = "label-info", default)]
    label_info: Vec<LabelInfo>,
    #[serde(default)]
    media: Vec<Medium>,
}

#[derive(Deserialize)]
struct LabelInfo {
    label: Option<Label>,
}

#[derive(Deserialize)]
struct Label {
    name: String,
}

#[derive(Deserialize)]
struct Medium {
    position: Option<u32>,
    #[serde(default)]
    discs: Vec<Disc>,
    #[serde(default)]
    tracks: Vec<MbTrack>,
}

#[derive(Deserialize)]
struct Disc {
    id: String,
}

#[derive(Deserialize)]
struct MbTrack {
    id: Option<String>,
    position: Option<u32>,
    title: String,
    length: Option<u64>,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<ArtistCredit>,
    recording: Option<Recording>,
}

#[derive(Deserialize)]
struct Recording {
    id: String,
}

fn credit_name(c: &[ArtistCredit]) -> Option<String> {
    if c.is_empty() {
        return None;
    }
    Some(
        c.iter()
            .map(|a| format!("{}{}", a.name, a.joinphrase))
            .collect::<String>()
            .trim()
            .to_string(),
    )
}

impl MusicBrainzClient {
    pub fn new() -> Result<Self, MetadataError> {
        Ok(Self {
            client: http_client()?,
            base: DEFAULT_BASE.into(),
        })
    }

    pub fn with_base_url(mut self, base: &str) -> Self {
        self.base = base.trim_end_matches('/').to_string();
        self
    }

    /// Releases correspondant au disque. `toc` (format `1+12+leadout+…`) permet
    /// une recherche approchée si l'identifiant exact est inconnu.
    pub fn lookup_disc(
        &self,
        disc_id: &str,
        toc: &str,
        track_count: usize,
    ) -> Result<Vec<AlbumMetadata>, MetadataError> {
        throttle();
        let resp = self
            .client
            .get(format!("{}/discid/{disc_id}", self.base))
            .query(&[
                ("toc", toc),
                ("inc", "recordings+artist-credits+labels"),
                ("cdstubs", "no"),
                ("fmt", "json"),
            ])
            .send()?;
        match resp.status().as_u16() {
            200 => {}
            404 => return Ok(Vec::new()),
            503 => {
                return Err(MetadataError::Network(
                    "MusicBrainz surchargé (HTTP 503), réessayez".into(),
                ));
            }
            s => return Err(MetadataError::Network(format!("MusicBrainz : HTTP {s}"))),
        }
        let body: DiscIdResponse = resp
            .json()
            .map_err(|e| MetadataError::Parse(e.to_string()))?;
        Ok(body
            .releases
            .into_iter()
            .filter_map(|r| convert(r, disc_id, track_count))
            .collect())
    }
}

fn convert(r: Release, disc_id: &str, track_count: usize) -> Option<AlbumMetadata> {
    let disc_total = r.media.len() as u32;
    // Support : celui qui porte l'identifiant, sinon le premier de même taille.
    let medium = r
        .media
        .iter()
        .find(|m| m.discs.iter().any(|d| d.id == disc_id))
        .or_else(|| r.media.iter().find(|m| m.tracks.len() == track_count))
        .or_else(|| r.media.first())?;
    let album_artist = credit_name(&r.artist_credit).unwrap_or_else(|| "Artiste inconnu".into());
    let tracks = medium
        .tracks
        .iter()
        .enumerate()
        .map(|(i, t)| TrackMetadata {
            number: t.position.unwrap_or(i as u32 + 1),
            title: t.title.clone(),
            artist: credit_name(&t.artist_credit).filter(|a| *a != album_artist),
            duration_ms: t.length,
            musicbrainz_track_id: t.id.clone(),
            musicbrainz_recording_id: t.recording.as_ref().map(|r| r.id.clone()),
        })
        .collect();
    Some(AlbumMetadata {
        title: r.title,
        artist: album_artist,
        year: r
            .date
            .as_deref()
            .and_then(|d| d.get(..4))
            .and_then(|y| y.parse().ok()),
        date: r.date.filter(|d| !d.is_empty()),
        genre: None,
        label: r
            .label_info
            .into_iter()
            .find_map(|l| l.label.map(|l| l.name)),
        country: r.country,
        disc_number: medium.position.unwrap_or(1),
        disc_total: disc_total.max(1),
        tracks,
        musicbrainz_id: Some(r.id),
        musicbrainz_artist_id: r
            .artist_credit
            .first()
            .and_then(|a| a.artist.as_ref())
            .map(|a| a.id.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testserver::{Route, serve};

    const RESPONSE: &str = r#"{"releases":[{
        "id":"rel-1","title":"Back in Black","date":"1980-07-25","country":"AU",
        "artist-credit":[{"name":"AC/DC","joinphrase":"","artist":{"id":"art-1"}}],
        "label-info":[{"label":{"name":"Albert Productions"}}],
        "media":[
          {"position":1,"discs":[{"id":"OTHER"}],"tracks":[{"position":1,"title":"Bonus","length":1000}]},
          {"position":2,"discs":[{"id":"DISCID-"}],"tracks":[
            {"id":"t1","position":1,"title":"Hells Bells","length":312000,"recording":{"id":"r1"},
             "artist-credit":[{"name":"AC/DC","joinphrase":""}]},
            {"id":"t2","position":2,"title":"Shoot to Thrill","length":317000,"recording":{"id":"r2"},
             "artist-credit":[{"name":"AC/DC","joinphrase":" feat. "},{"name":"Invité","joinphrase":""}]}
          ]}
        ]}]}"#;

    #[test]
    fn parses_release_and_picks_matching_medium() {
        let srv = serve(vec![Route {
            prefix: "/discid/DISCID-",
            status: 200,
            body: RESPONSE.as_bytes().to_vec(),
        }]);
        let c = MusicBrainzClient::new().unwrap().with_base_url(&srv.base);
        let r = c.lookup_disc("DISCID-", "1+2+1000+150+500", 2).unwrap();
        assert_eq!(r.len(), 1);
        let a = &r[0];
        assert_eq!(a.title, "Back in Black");
        assert_eq!(a.artist, "AC/DC");
        assert_eq!(a.year, Some(1980));
        assert_eq!(a.label.as_deref(), Some("Albert Productions"));
        assert_eq!((a.disc_number, a.disc_total), (2, 2));
        assert_eq!(a.tracks.len(), 2);
        assert_eq!(a.tracks[0].title, "Hells Bells");
        assert_eq!(a.tracks[0].artist, None, "même artiste que l'album");
        assert_eq!(a.tracks[1].artist.as_deref(), Some("AC/DC feat. Invité"));
        assert_eq!(a.tracks[1].musicbrainz_recording_id.as_deref(), Some("r2"));
        assert_eq!(a.musicbrainz_artist_id.as_deref(), Some("art-1"));
        let req = &srv.requests.lock().unwrap()[0];
        assert!(
            req.contains("toc=1%2B2%2B1000%2B150%2B500") || req.contains("toc=1+2+1000+150+500"),
            "{req}"
        );
        assert!(
            req.to_lowercase().contains("user-agent: discogre/"),
            "{req}"
        );
    }

    #[test]
    fn unknown_disc_is_empty() {
        let srv = serve(vec![]);
        let c = MusicBrainzClient::new().unwrap().with_base_url(&srv.base);
        assert!(c.lookup_disc("NOPE", "1+1+100+150", 1).unwrap().is_empty());
    }
}
