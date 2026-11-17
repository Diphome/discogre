//! Choix du titre principal et détection des playlists obfusquées (spec §5.2).

use crate::DvdTitle;
use serde::Serialize;

/// Durée minimale d'un titre candidat.
pub const MIN_DURATION_SECS: f64 = 60.0;
/// Tolérance relative pour considérer deux durées comme « identiques ».
const SIMILAR: f64 = 0.02;
/// Nombre de titres de durée identique à partir duquel on suspecte une obfuscation.
const OBFUSCATION_THRESHOLD: usize = 5;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Selection {
    /// Titre principal (numéro global), `None` si aucun titre exploitable.
    pub main: Option<u32>,
    pub obfuscated: bool,
    /// Titres de durée proche du maximum (diagnostic).
    pub similar: Vec<u32>,
}

pub fn select_main(titles: &[DvdTitle]) -> Selection {
    // Filtre : durée minimale et doublons de séquence de cellules.
    let mut candidates: Vec<&DvdTitle> = Vec::new();
    for t in titles
        .iter()
        .filter(|t| t.duration_secs >= MIN_DURATION_SECS)
    {
        if !candidates
            .iter()
            .any(|c| c.cells == t.cells && !t.cells.is_empty())
        {
            candidates.push(t);
        }
    }
    let Some(max) = candidates.iter().map(|t| t.duration_secs).reduce(f64::max) else {
        return Selection {
            main: None,
            obfuscated: false,
            similar: Vec::new(),
        };
    };
    let similar: Vec<&DvdTitle> = candidates
        .iter()
        .copied()
        .filter(|t| (max - t.duration_secs) / max <= SIMILAR)
        .collect();
    let obfuscated = similar.len() >= OBFUSCATION_THRESHOLD;
    let main = if obfuscated {
        // Le vrai film lit le disque dans l'ordre ; les leurres sautent partout.
        similar
            .iter()
            .min_by(|a, b| {
                a.backward_jumps()
                    .cmp(&b.backward_jumps())
                    .then(b.duration_secs.total_cmp(&a.duration_secs))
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
        similar: similar.iter().map(|t| t.index).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifo::{Aspect, VideoAttr, VideoStandard};

    fn title(index: u32, duration: f64, cells: Vec<(u32, u32)>) -> DvdTitle {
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
            audio_streams: vec![],
            subtitle_streams: vec![],
            cells,
            size_bytes: 0,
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
