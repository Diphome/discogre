//! Choix du titre principal et détection des playlists obfusquées (spec §5.2).

use crate::DvdTitle;
use serde::Serialize;

/// Durée minimale d'un titre candidat.
pub const MIN_DURATION_SECS: f64 = 60.0;
/// Tolérance relative pour considérer deux durées comme « identiques ».
const SIMILAR: f64 = 0.02;
/// Nombre de titres de durée identique à partir duquel on suspecte une obfuscation.
const OBFUSCATION_THRESHOLD: usize = 5;
/// Durée minimale d'un groupe de leurres (ce sont des copies du film).
const OBFUSCATION_MIN_SECS: f64 = 20.0 * 60.0;
/// Débit plausible minimal d'un vrai titre (~0,4 Mbit/s) : en dessous,
/// les cellules ne contiennent quasiment rien (titre piège).
const MIN_BYTES_PER_SEC: f64 = 50_000.0;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Selection {
    /// Titre principal (numéro global), `None` si aucun titre exploitable.
    pub main: Option<u32>,
    pub obfuscated: bool,
    /// Titres du groupe de durées le plus fourni (diagnostic).
    pub similar: Vec<u32>,
}

fn plausible(t: &DvdTitle) -> bool {
    !t.audio_streams.is_empty() && t.size_bytes as f64 / t.duration_secs >= MIN_BYTES_PER_SEC
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() / a.max(b) <= SIMILAR
}

/// Plus grand groupe de titres de durées proches (à égalité, le plus long).
fn largest_cluster<'a>(titles: &[&'a DvdTitle]) -> Vec<&'a DvdTitle> {
    titles
        .iter()
        .map(|t| {
            let members: Vec<&DvdTitle> = titles
                .iter()
                .copied()
                .filter(|o| close(o.duration_secs, t.duration_secs))
                .collect();
            (members, t.duration_secs)
        })
        .max_by(|(a, da), (b, db)| a.len().cmp(&b.len()).then(da.total_cmp(db)))
        .map(|(m, _)| m)
        .unwrap_or_default()
}

pub fn select_main(titles: &[DvdTitle]) -> Selection {
    let long: Vec<&DvdTitle> = titles
        .iter()
        .filter(|t| t.duration_secs >= MIN_DURATION_SECS)
        .collect();
    let mut candidates: Vec<&DvdTitle> = long.iter().copied().filter(|t| plausible(t)).collect();
    if candidates.is_empty() {
        // Disque atypique (titres muets…) : on garde tout ce qui est assez long.
        candidates = long;
    }
    if candidates.is_empty() {
        return Selection {
            main: None,
            obfuscated: false,
            similar: Vec::new(),
        };
    }
    let duplicates = |t: &DvdTitle| candidates.iter().filter(|o| o.cells == t.cells).count();
    let cluster = largest_cluster(&candidates);
    // Des leurres réutilisent les mêmes cellules (copies ou sauts arrière) ;
    // des épisodes de série, eux, sont disjoints et linéaires.
    let reuses_cells = cluster
        .iter()
        .any(|t| t.backward_jumps() > 0 || duplicates(t) > 1);
    let obfuscated = cluster.len() >= OBFUSCATION_THRESHOLD
        && cluster
            .iter()
            .all(|t| t.duration_secs >= OBFUSCATION_MIN_SECS)
        && reuses_cells;
    let main = if obfuscated {
        // Le vrai film lit le disque dans l'ordre, lit le plus de données,
        // et n'est pas dupliqué à l'identique.
        cluster
            .iter()
            .min_by(|a, b| {
                a.backward_jumps()
                    .cmp(&b.backward_jumps())
                    .then(b.size_bytes.cmp(&a.size_bytes))
                    .then(duplicates(a).cmp(&duplicates(b)))
                    .then(a.index.cmp(&b.index))
            })
            .map(|t| t.index)
    } else {
        candidates
            .iter()
            .max_by(|a, b| {
                a.duration_secs
                    .total_cmp(&b.duration_secs)
                    .then(a.chapters.cmp(&b.chapters))
                    // À égalité, le plus petit numéro l'emporte.
                    .then(b.index.cmp(&a.index))
            })
            .map(|t| t.index)
    };
    Selection {
        main,
        obfuscated,
        similar: if obfuscated {
            cluster.iter().map(|t| t.index).collect()
        } else {
            Vec::new()
        },
    }
}

/// Titre factice pour les tests des crates dépendantes.
#[doc(hidden)]
pub mod tests_support {
    use crate::DvdTitle;
    use crate::ifo::{Aspect, VideoAttr, VideoStandard};

    pub fn title() -> DvdTitle {
        DvdTitle {
            index: 1,
            vts: 1,
            vts_ttn: 1,
            duration_secs: 100.0,
            chapters: 1,
            angles: 1,
            video: VideoAttr {
                mpeg_version: 2,
                standard: VideoStandard::Pal,
                aspect: Aspect::Ratio16x9,
                width: 720,
                height: 576,
                letterboxed: false,
                film_mode: false,
            },
            audio_streams: vec![],
            subtitle_streams: vec![],
            cells: vec![],
            size_bytes: 0,
            extents: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifo::{Aspect, VideoAttr, VideoStandard};

    fn title(index: u32, duration: f64, cells: Vec<(u32, u32)>) -> DvdTitle {
        let size_bytes = cells.iter().map(|(a, b)| u64::from(b - a) + 1).sum::<u64>() * 2048;
        DvdTitle {
            index,
            vts: 1,
            vts_ttn: index as u8,
            duration_secs: duration,
            chapters: 10,
            angles: 1,
            video: VideoAttr {
                mpeg_version: 2,
                standard: VideoStandard::Pal,
                aspect: Aspect::Ratio16x9,
                width: 720,
                height: 576,
                letterboxed: false,
                film_mode: false,
            },
            audio_streams: vec![crate::AudioStream {
                index: 0,
                language: Some("fr".into()),
                codec: crate::ifo::AudioCodec::Ac3,
                channels: 6,
                sample_rate: 48_000,
                purpose: crate::ifo::StreamPurpose::Normal,
            }],
            subtitle_streams: vec![],
            cells,
            size_bytes,
            extents: vec![],
        }
    }

    fn seq(start: u32, n: u32) -> Vec<(u32, u32)> {
        (0..n)
            .map(|i| (start + i * 100, start + i * 100 + 99))
            .collect()
    }

    #[test]
    fn normal_disc_picks_longest() {
        let t = vec![
            title(1, 30.0, seq(0, 1)),     // trop court
            title(2, 6500.0, seq(0, 20)),  // film
            title(3, 900.0, seq(5000, 5)), // bonus
            title(4, 6500.0, seq(0, 20)),  // doublon du film
        ];
        let s = select_main(&t);
        assert_eq!(s.main, Some(2));
        assert!(!s.obfuscated);
    }

    #[test]
    fn obfuscated_disc_picks_monotonic_title() {
        let mut t = Vec::new();
        for i in 1..=8u32 {
            // Leurres : mêmes cellules mélangées (sauts arrière).
            let mut cells = seq(0, 20);
            cells.rotate_left(i as usize);
            cells.swap(3, 15);
            t.push(title(i, 6000.0 + i as f64, cells));
        }
        t.push(title(9, 6001.0, seq(0, 20)));
        let s = select_main(&t);
        assert!(s.obfuscated);
        assert_eq!(s.main, Some(9));
        assert_eq!(s.similar.len(), 9);
    }

    /// Calqué sur un vrai DVD Disney (Pirates des Caraïbes 4, PAL) :
    /// copies linéaires mais partielles, leurres à sauts, un seul vrai titre,
    /// et un titre piège très long sans audio ni données.
    #[test]
    fn disney_style_obfuscation() {
        let mut t = Vec::new();
        let partial: Vec<(u32, u32)> = seq(0, 32)
            .into_iter()
            .map(|(a, b)| (a, a + (b - a) / 2))
            .collect();
        for i in 1..=10 {
            t.push(title(i, 7850.0, partial.clone()));
        }
        for i in 11..=20 {
            let mut c = seq(0, 32);
            c.swap(2, 20);
            c.swap(5, 9);
            t.push(title(i, 7400.0 + i as f64 * 20.0, c));
        }
        t.push(title(33, 7850.0, seq(0, 32)));
        let mut junk = title(96, 13751.0, vec![(0, 15)]);
        junk.audio_streams.clear();
        t.push(junk);
        let s = select_main(&t);
        assert!(s.obfuscated);
        assert_eq!(s.main, Some(33));
    }

    #[test]
    fn series_without_play_all_is_not_obfuscation() {
        let t: Vec<_> = (1..=6)
            .map(|i| title(i, 1320.0 + i as f64 * 3.0, seq(i * 10_000_000, 8)))
            .collect();
        let s = select_main(&t);
        assert!(!s.obfuscated);
        assert_eq!(s.main, Some(6));
    }

    #[test]
    fn tv_series_is_not_obfuscation() {
        // « Lecture de tous » + 4 épisodes de ~44 min.
        let t = vec![
            title(1, 4.0 * 2640.0, seq(0, 40)),
            title(2, 2640.0, seq(0, 10)),
            title(3, 2655.0, seq(1000, 10)),
            title(4, 2630.0, seq(2000, 10)),
            title(5, 2660.0, seq(3000, 10)),
        ];
        let s = select_main(&t);
        assert_eq!(s.main, Some(1));
        assert!(!s.obfuscated);
    }

    #[test]
    fn empty_or_short_only() {
        assert_eq!(select_main(&[]).main, None);
        assert_eq!(select_main(&[title(1, 10.0, seq(0, 1))]).main, None);
    }

    #[test]
    fn tie_prefers_more_chapters_then_lowest_index() {
        let mut a = title(3, 5000.0, seq(0, 5));
        let b = title(2, 5000.0, seq(9000, 5));
        a.chapters = 20;
        assert_eq!(select_main(&[a.clone(), b.clone()]).main, Some(3));
        a.chapters = 10;
        assert_eq!(select_main(&[a, b]).main, Some(2));
    }
}
