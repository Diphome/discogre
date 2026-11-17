//! Analyse des DVD vidéo : lecture des IFO via libdvdread, construction des
//! titres et choix du titre principal.

pub mod geometry;
pub mod ifo;
mod reader;
pub mod select;
pub mod title;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use geometry::Geometry;
pub use reader::Reader;
pub use select::{Selection, select_main};
pub use title::{AudioStream, DvdTitle, Extent, SubtitleStream, format_duration};

#[derive(Debug, Clone, serde::Serialize)]
pub struct DvdDisc {
    pub source: PathBuf,
    pub volume_label: Option<String>,
    pub titles: Vec<DvdTitle>,
    /// Taille et couches ; `None` pour un dossier VIDEO_TS.
    pub geometry: Option<Geometry>,
    /// Problèmes non bloquants rencontrés pendant l'analyse.
    pub warnings: Vec<String>,
}

impl DvdDisc {
    /// Ouvre et analyse un DVD (périphérique, ISO ou dossier VIDEO_TS).
    pub fn open(source: &Path) -> Result<Self, DvdError> {
        let reader = Reader::open(source)?;
        let vmg_data = reader.read_ifo(0).map_err(|e| match e {
            DvdError::Read { .. } => DvdError::NoVideoTs,
            e => e,
        })?;
        let vmg = ifo::parse_vmg(&vmg_data).map_err(|e| DvdError::Ifo {
            file: "VIDEO_TS.IFO".into(),
            error: e,
        })?;
        let mut warnings = Vec::new();
        let mut vts_cache: BTreeMap<u8, Option<ifo::Vts>> = BTreeMap::new();
        let mut titles = Vec::new();
        for (i, entry) in vmg.titles.iter().enumerate() {
            let index = i as u32 + 1;
            let vts = vts_cache.entry(entry.vts).or_insert_with(|| {
                let file = format!("VTS_{:02}_0.IFO", entry.vts);
                match reader
                    .read_ifo(entry.vts)
                    .and_then(|d| ifo::parse_vts(&d).map_err(|e| DvdError::Ifo { file, error: e }))
                {
                    Ok(v) => Some(v),
                    Err(e) => {
                        warnings.push(format!("{e} — titres du VTS {} ignorés", entry.vts));
                        None
                    }
                }
            });
            let Some(vts) = vts else { continue };
            match DvdTitle::build(index, entry, vts) {
                Some(t) => titles.push(t),
                None => warnings.push(format!(
                    "titre {index} : références PTT/PGC invalides, ignoré"
                )),
            }
        }
        Ok(Self {
            source: source.to_path_buf(),
            volume_label: reader.volume_label(),
            geometry: Geometry::probe(source),
            titles,
            warnings,
        })
    }

    pub fn title(&self, index: u32) -> Option<&DvdTitle> {
        self.titles.iter().find(|t| t.index == index)
    }

    pub fn select_main(&self) -> Selection {
        select_main(&self.titles)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DvdError {
    #[error("impossible d'ouvrir le DVD : {0}")]
    Open(String),
    #[error("structure DVD invalide : VIDEO_TS introuvable (disque de données ?)")]
    NoVideoTs,
    #[error("lecture de {file} impossible : {message}")]
    Read { file: String, message: String },
    #[error("{file} invalide : {error}")]
    Ifo { file: String, error: ifo::IfoError },
}

/// Arguments ffmpeg du remux sans perte d'un titre (étape 1, spec §5.3).
/// `maps` : spécificateurs `-map` (vide = tous les flux).
pub fn remux_args(
    source: &Path,
    title: u32,
    output: &Path,
    maps: &[String],
    metadata: &[(String, String)],
) -> Vec<String> {
    let mut a: Vec<String> = [
        "-f",
        "dvdvideo",
        "-title",
        &title.to_string(),
        "-angle",
        "1",
        "-i",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    a.push(source.to_string_lossy().into_owned());
    if maps.is_empty() {
        a.extend(["-map".into(), "0".into()]);
    }
    for m in maps {
        a.extend(["-map".into(), m.clone()]);
    }
    a.extend(
        ["-c", "copy", "-max_muxing_queue_size", "4096"]
            .iter()
            .map(|s| s.to_string()),
    );
    for (k, v) in metadata {
        a.push("-metadata".into());
        a.push(format!("{k}={v}"));
    }
    a.extend([
        "-f".into(),
        "matroska".into(),
        output.to_string_lossy().into_owned(),
    ]);
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remux_args_shape() {
        let a = remux_args(
            Path::new("/dev/sr0"),
            3,
            Path::new("/tmp/t.mkv"),
            &[],
            &[("title".into(), "Alien".into())],
        );
        let s = a.join(" ");
        assert_eq!(
            s,
            "-f dvdvideo -title 3 -angle 1 -i /dev/sr0 -map 0 -c copy -max_muxing_queue_size 4096 -metadata title=Alien -f matroska /tmp/t.mkv"
        );
    }

    #[test]
    fn open_missing_source_fails_cleanly() {
        assert!(DvdDisc::open(Path::new("/nonexistent/discogre.iso")).is_err());
    }

    #[test]
    fn build_titles_from_synthetic_ifos() {
        use ifo::build::*;
        let vmg = ifo::parse_vmg(&vmg(&[(1, 2, 1, 1), (1, 1, 1, 2), (1, 1, 1, 9)], 1)).unwrap();
        let vts = ifo::parse_vts(&ifo::build::vts(
            (0b0101_1100, 0),
            &[(0, 5, "fr"), (0, 1, "en")],
            &["fr"],
            &[vec![(1, 1), (1, 2)], vec![(2, 1)]],
            &[
                PgcSpec {
                    time: (1, 30, 0, 0),
                    // 2 cellules + un bloc de 2 angles (seul l'angle 1 compte).
                    cells: vec![
                        (0, 99, 0, 0),
                        (100, 199, 1, 1),
                        (200, 299, 1, 3),
                        (300, 399, 0, 0),
                    ],
                    audio_available: vec![true, false],
                    subp_available: vec![true],
                },
                PgcSpec {
                    time: (0, 1, 30, 0),
                    cells: vec![(1000, 1099, 0, 0)],
                    audio_available: vec![true, true],
                    subp_available: vec![],
                },
            ],
        ))
        .unwrap();
        let t1 = DvdTitle::build(1, &vmg.titles[0], &vts).unwrap();
        assert_eq!(t1.duration_secs, 5400.0);
        assert_eq!(t1.chapters, 2);
        assert_eq!(t1.cells, vec![(0, 99), (100, 199), (300, 399)]);
        assert_eq!(t1.size_bytes, 300 * 2048);
        assert_eq!(
            t1.audio_streams.len(),
            1,
            "piste en non disponible dans la PGC"
        );
        assert_eq!(t1.subtitle_streams.len(), 1);
        // 16:9 : n° physique « wide » (bits 16-20) ; le générateur met 0 → 0x20.
        assert_eq!(t1.subtitle_streams[0].stream_id, 0x20);
        let t2 = DvdTitle::build(2, &vmg.titles[1], &vts).unwrap();
        assert_eq!(t2.audio_streams.len(), 2);
        // vts_ttn 9 inexistant.
        assert!(DvdTitle::build(3, &vmg.titles[2], &vts).is_none());
    }
}
