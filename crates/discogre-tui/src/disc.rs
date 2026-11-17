//! Rendu du disque vu de dessus : la spirale de lecture est découpée en
//! anneaux concentriques, chacun parcouru dans le sens horaire depuis le haut.
//! La surface d'un anneau étant proportionnelle à son nombre de secteurs,
//! les proportions affichées sont celles du disque.

use discogre_core::{DiscMap, DiscProgress};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

/// Rayons relatifs au bord du disque (60 mm).
const DATA_START: f64 = 0.40; // 24 mm
const CLAMP_START: f64 = 0.30;
/// Les caractères d'un terminal sont environ deux fois plus hauts que larges.
pub const CHAR_ASPECT: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Hors du disque ou trou central.
    Empty,
    /// Zone de serrage, sans données.
    Hub,
    /// Zone non gravée.
    Blank,
    /// Données hors du titre.
    Other,
    Todo,
    Done,
    Current,
}

impl Spot {
    pub fn symbol(self) -> &'static str {
        match self {
            Spot::Empty | Spot::Blank => " ",
            Spot::Hub => "○",
            Spot::Other => "·",
            Spot::Todo => "░",
            Spot::Done => "█",
            Spot::Current => "▓",
        }
    }

    pub fn style(self, accent: Color) -> Style {
        let fg = match self {
            Spot::Empty | Spot::Blank => Color::Reset,
            Spot::Hub | Spot::Other => Color::DarkGray,
            Spot::Todo => Color::Gray,
            Spot::Done => Color::Green,
            Spot::Current => accent,
        };
        Style::default().fg(fg)
    }
}

/// Grille `h` lignes × `h * CHAR_ASPECT` colonnes d'une couche.
pub fn grid(map: &DiscMap, progress: &DiscProgress, layer: usize, h: u16) -> Vec<Vec<Spot>> {
    let w = h * CHAR_ASPECT;
    let bands = (h / 3).max(3) as f64;
    // Secteur de chaque case (None = pas de données).
    let mut sectors: Vec<Vec<(Spot, Option<u64>)>> = Vec::with_capacity(h as usize);
    for y in 0..h {
        let mut row = Vec::with_capacity(w as usize);
        for x in 0..w {
            let dx = (f64::from(x) + 0.5) / f64::from(w) * 2.0 - 1.0;
            let dy = (f64::from(y) + 0.5) / f64::from(h) * 2.0 - 1.0;
            let r = dx.hypot(dy);
            let cell = if !(CLAMP_START..=1.0).contains(&r) {
                (Spot::Empty, None)
            } else if r < DATA_START {
                (Spot::Hub, None)
            } else {
                // Surface ∝ r² : fraction radiale de la zone de données.
                let f = (r * r - DATA_START * DATA_START) / (1.0 - DATA_START * DATA_START);
                let band = (f * bands).floor().min(bands - 1.0);
                let angle = (dx.atan2(-dy) / std::f64::consts::TAU).rem_euclid(1.0);
                match map.sector_at(layer, (band + angle) / bands) {
                    Some(s) => (Spot::Other, Some(s)),
                    None => (Spot::Blank, None),
                }
            };
            row.push(cell);
        }
        sectors.push(row);
    }
    // Étendue d'une case, pour repérer la position courante.
    let data_cells = sectors.iter().flatten().filter(|c| c.1.is_some()).count();
    let span = map.layer_capacity() / data_cells.max(1) as u64;
    sectors
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|(spot, s)| match s {
                    None => spot,
                    Some(s) if progress.current.is_some_and(|c| c.abs_diff(s) <= span) => {
                        Spot::Current
                    }
                    Some(s) if progress.is_done(s) => Spot::Done,
                    Some(s) if map.in_title(s) => Spot::Todo,
                    Some(_) => Spot::Other,
                })
                .collect()
        })
        .collect()
}

/// Hauteur de disque utilisable et nombre de couches affichées dans `area`
/// (intérieur du cadre, deux lignes de légende comprises) ; `None` si trop petit.
pub fn fit(map: &DiscMap, width: u16, height: u16) -> Option<(u16, usize)> {
    const MIN: u16 = 9;
    let h = height.saturating_sub(2);
    let one = h.min(width / CHAR_ASPECT);
    let two = h.min(width.saturating_sub(2) / (2 * CHAR_ASPECT));
    // Deux couches côte à côte seulement si elles restent assez grandes.
    if map.layers() == 2 && two >= MIN && two * 3 >= one * 2 {
        Some((two, 2))
    } else {
        (one >= MIN).then_some((one, 1))
    }
}

/// Dessine la ou les couches dans `area` ; retourne le nombre de couches dessinées.
pub fn render(
    map: &DiscMap,
    fraction: f64,
    area: Rect,
    buf: &mut Buffer,
    accent: Color,
) -> Option<usize> {
    let (h, n) = fit(map, area.width, area.height)?;
    let progress = map.progress(fraction);
    let current_layer = progress
        .current
        .map(|c| map.layer_of(c))
        .unwrap_or(if fraction >= 1.0 { map.layers() - 1 } else { 0 });
    let layers: Vec<usize> = if n == 2 {
        vec![0, 1]
    } else {
        vec![current_layer]
    };
    let w = h * CHAR_ASPECT;
    let total_w = w * n as u16 + if n == 2 { 2 } else { 0 };
    let x0 = area.x + area.width.saturating_sub(total_w) / 2;
    for (i, layer) in layers.iter().enumerate() {
        let left = x0 + i as u16 * (w + 2);
        for (y, row) in grid(map, &progress, *layer, h).iter().enumerate() {
            for (x, spot) in row.iter().enumerate() {
                if *spot == Spot::Empty {
                    continue;
                }
                buf[(left + x as u16, area.y + y as u16)]
                    .set_symbol(spot.symbol())
                    .set_style(spot.style(accent));
            }
        }
        if map.layers() == 2 {
            let label = format!("couche {layer}");
            let lx = left + w.saturating_sub(label.chars().count() as u16) / 2;
            buf.set_string(lx, area.y + h, label, Style::default().fg(Color::DarkGray));
        }
    }
    let legend = [
        (Spot::Done, " lu  "),
        (Spot::Current, " en lecture  "),
        (Spot::Todo, " à lire  "),
        (Spot::Other, " hors titre"),
    ];
    let len: usize = legend.iter().map(|(_, t)| 1 + t.chars().count()).sum();
    let mut x = area.x + area.width.saturating_sub(len as u16) / 2;
    let y = area.y + area.height - 1;
    for (spot, text) in legend {
        buf.set_string(x, y, spot.symbol(), spot.style(accent));
        buf.set_string(x + 1, y, text, Style::default());
        x += 1 + text.chars().count() as u16;
    }
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use discogre_dvd::Extent;

    fn map() -> DiscMap {
        DiscMap {
            total_sectors: 3_822_865,
            layer_break: Some(2_074_288),
            opposite_track_path: true,
            extents: vec![
                Extent {
                    first: 1_000_000,
                    last: 1_499_999,
                    duration_secs: 10.0,
                },
                Extent {
                    first: 100_000,
                    last: 599_999,
                    duration_secs: 10.0,
                },
                Extent {
                    first: 2_500_000,
                    last: 3_499_999,
                    duration_secs: 20.0,
                },
            ],
        }
    }

    fn count(g: &[Vec<Spot>], s: Spot) -> usize {
        g.iter().flatten().filter(|x| **x == s).count()
    }

    #[test]
    fn grid_reflects_progress() {
        let m = map();
        let g = grid(&m, &m.progress(0.0), 0, 20);
        assert_eq!(g.len(), 20);
        assert_eq!(g[0].len(), 40);
        assert_eq!(count(&g, Spot::Done), 0);
        assert!(count(&g, Spot::Todo) > 0 && count(&g, Spot::Other) > 0);
        assert!(count(&g, Spot::Hub) > 0);
        assert!(count(&g, Spot::Current) > 0);

        // 50 % : les deux cellules de la couche 0 sont lues.
        let g = grid(&m, &m.progress(0.5), 0, 20);
        assert_eq!(count(&g, Spot::Todo), 0);
        assert!(count(&g, Spot::Done) > 0);
        let g1 = grid(&m, &m.progress(0.5), 1, 20);
        assert_eq!(count(&g1, Spot::Done), 0);
        assert!(count(&g1, Spot::Todo) > 0);
    }

    #[test]
    fn fits_two_layers_when_wide() {
        let m = map();
        assert_eq!(fit(&m, 100, 24), Some((22, 2)));
        assert_eq!(fit(&m, 50, 24), Some((22, 1)));
        assert_eq!(fit(&m, 50, 8), None);
    }
}
