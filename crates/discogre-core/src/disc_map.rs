//! Carte des secteurs d'un titre DVD et position de lecture sur le disque.
//!
//! ffmpeg ne donne que le temps écoulé : la position est déduite de la durée
//! de chaque cellule (à défaut, de sa taille). Précision : la cellule près.

use discogre_dvd::{DvdTitle, Extent, Geometry};

/// Capacité nominale d'une couche, en secteurs (DVD-5 / couche d'un DVD-9).
const SINGLE_LAYER_CAPACITY: u64 = 2_295_104;
const DUAL_LAYER_CAPACITY: u64 = 2_086_912;

#[derive(Debug, Clone, PartialEq)]
pub struct DiscMap {
    pub total_sectors: u64,
    /// Premier secteur de la couche 1.
    pub layer_break: Option<u64>,
    /// Couche 1 lue du bord vers le centre.
    pub opposite_track_path: bool,
    /// Cellules du titre, dans l'ordre de lecture.
    pub extents: Vec<Extent>,
}

/// État de lecture à un instant donné.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DiscProgress {
    /// Plages de secteurs déjà lues (bornes incluses).
    pub done: Vec<(u64, u64)>,
    /// Secteur en cours de lecture.
    pub current: Option<u64>,
}

impl DiscMap {
    /// `None` si le titre n'a pas de cellules.
    pub fn new(title: &DvdTitle, geometry: Option<Geometry>) -> Option<Self> {
        if title.extents.is_empty() {
            return None;
        }
        let max = title.extents.iter().map(|e| e.last + 1).max().unwrap_or(0);
        Some(match geometry {
            Some(g) => Self {
                total_sectors: g.total_sectors.max(max),
                layer_break: g.layer_break,
                opposite_track_path: g.opposite_track_path,
                extents: title.extents.clone(),
            },
            None => Self {
                total_sectors: max,
                layer_break: None,
                opposite_track_path: false,
                extents: title.extents.clone(),
            },
        })
    }

    pub fn layers(&self) -> usize {
        if self.layer_break.is_some() { 2 } else { 1 }
    }

    /// Secteurs d'une couche à pleine capacité.
    pub fn layer_capacity(&self) -> u64 {
        match self.layer_break {
            Some(lb) => DUAL_LAYER_CAPACITY.max(lb),
            None => SINGLE_LAYER_CAPACITY.max(self.total_sectors),
        }
    }

    /// Plage logique `[début, fin)` d'une couche.
    fn layer_range(&self, layer: usize) -> (u64, u64) {
        match (self.layer_break, layer) {
            (Some(lb), 0) => (0, lb),
            (Some(lb), _) => (lb, self.total_sectors),
            (None, _) => (0, self.total_sectors),
        }
    }

    pub fn layer_of(&self, sector: u64) -> usize {
        match self.layer_break {
            Some(lb) if sector >= lb => 1,
            _ => 0,
        }
    }

    /// Secteur situé à la fraction `f` (0 = centre, 1 = bord) de la zone de
    /// données d'une couche ; `None` si cette zone n'est pas gravée.
    pub fn sector_at(&self, layer: usize, f: f64) -> Option<u64> {
        let (start, end) = self.layer_range(layer);
        let off = (f.clamp(0.0, 1.0) * self.layer_capacity() as f64) as u64;
        let s = if layer == 1 && self.opposite_track_path {
            // OTP : la couche 1 repart du rayon où la couche 0 s'arrête.
            (2 * start).checked_sub(off + 1)?
        } else {
            start + off
        };
        (s >= start && s < end).then_some(s)
    }

    fn weights(&self) -> Vec<f64> {
        let by_time = self.extents.iter().all(|e| e.duration_secs > 0.0);
        self.extents
            .iter()
            .map(|e| {
                if by_time {
                    e.duration_secs
                } else {
                    (e.last - e.first + 1) as f64
                }
            })
            .collect()
    }

    /// Durée totale des cellules (0 si inconnue).
    pub fn total_secs(&self) -> f64 {
        self.extents.iter().map(|e| e.duration_secs).sum()
    }

    /// Plages lues et position courante pour une fraction 0…1 du titre.
    pub fn progress(&self, fraction: f64) -> DiscProgress {
        let w = self.weights();
        let total: f64 = w.iter().sum();
        let mut left = fraction.clamp(0.0, 1.0) * total;
        let mut p = DiscProgress::default();
        for (e, w) in self.extents.iter().zip(w) {
            if left >= w {
                p.done.push((e.first, e.last));
                left -= w;
                continue;
            }
            let len = e.last - e.first + 1;
            let read = ((left / w) * len as f64) as u64;
            if read > 0 {
                p.done.push((e.first, e.first + read - 1));
            }
            p.current = Some(e.first + read.min(len - 1));
            break;
        }
        p
    }

    /// Le secteur appartient-il au titre ?
    pub fn in_title(&self, sector: u64) -> bool {
        self.extents
            .iter()
            .any(|e| sector >= e.first && sector <= e.last)
    }
}

impl DiscProgress {
    pub fn is_done(&self, sector: u64) -> bool {
        self.done.iter().any(|(a, b)| sector >= *a && sector <= *b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ext(first: u64, last: u64, secs: f64) -> Extent {
        Extent {
            first,
            last,
            duration_secs: secs,
        }
    }

    fn map(extents: Vec<Extent>) -> DiscMap {
        DiscMap {
            total_sectors: 3_822_865,
            layer_break: Some(2_074_288),
            opposite_track_path: true,
            extents,
        }
    }

    #[test]
    fn progress_follows_read_order_with_jumps() {
        // Lecture : 1000–1999 (10 s), puis retour à 0–999 (30 s).
        let m = map(vec![ext(1000, 1999, 10.0), ext(0, 999, 30.0)]);
        let p = m.progress(0.0);
        assert!(p.done.is_empty());
        assert_eq!(p.current, Some(1000));
        let p = m.progress(0.5); // 20 s : 1re cellule lue, 1/3 de la 2e
        assert_eq!(p.done, vec![(1000, 1999), (0, 332)]);
        assert_eq!(p.current, Some(333));
        let p = m.progress(1.0);
        assert_eq!(p.done.len(), 2);
        assert_eq!(p.current, None);
        assert!(p.is_done(500) && p.is_done(1500));
    }

    #[test]
    fn falls_back_to_size_without_durations() {
        let m = map(vec![ext(0, 99, 0.0), ext(100, 399, 0.0)]);
        assert_eq!(m.progress(0.25).current, Some(100));
    }

    #[test]
    fn otp_layer_one_reads_inward() {
        let m = map(vec![ext(0, 9, 1.0)]);
        let lb = 2_074_288;
        assert_eq!(m.sector_at(0, 0.0), Some(0));
        // Bord de la couche 0 non gravé au-delà de la limite.
        assert_eq!(m.sector_at(0, 1.0), None);
        // Couche 1 : le premier secteur est au même rayon que le dernier de la couche 0.
        let f = (lb - 1) as f64 / m.layer_capacity() as f64;
        let s = m.sector_at(1, f).unwrap();
        assert!((lb..lb + 2).contains(&s), "{s}");
        // Vers le centre, la couche 1 n'est gravée que jusqu'à la fin du volume.
        assert_eq!(m.sector_at(1, 0.0), None);
        assert_eq!(m.layer_of(lb), 1);
        assert_eq!(m.layers(), 2);
    }

    #[test]
    fn single_layer_without_geometry() {
        let mut t = discogre_dvd::select::tests_support::title();
        t.extents = vec![ext(500, 999, 5.0)];
        let m = DiscMap::new(&t, None).unwrap();
        assert_eq!(m.total_sectors, 1000);
        assert_eq!(m.layers(), 1);
        assert!(m.in_title(700) && !m.in_title(100));
        assert_eq!(m.sector_at(0, 1.0), None, "au-delà du volume");
        assert!(DiscMap::new(&discogre_dvd::select::tests_support::title(), None).is_none());
    }
}
