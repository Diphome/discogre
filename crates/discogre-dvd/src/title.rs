//! Titres DVD construits à partir des IFO.

use crate::ifo::{Aspect, AudioCodec, StreamPurpose, TitleEntry, VideoAttr, Vts};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DvdTitle {
    /// Numéro de titre global (1…99), celui de `ffmpeg -f dvdvideo -title`.
    pub index: u32,
    pub vts: u8,
    pub vts_ttn: u8,
    pub duration_secs: f64,
    pub chapters: u32,
    pub angles: u8,
    pub video: VideoAttr,
    pub audio_streams: Vec<AudioStream>,
    pub subtitle_streams: Vec<SubtitleStream>,
    /// Séquence de cellules lue (angle 1), en secteurs du VTS.
    #[serde(skip)]
    pub cells: Vec<(u32, u32)>,
    /// Taille estimée (somme des cellules).
    pub size_bytes: u64,
    /// Cellules lues, dans l'ordre, en secteurs absolus du disque.
    #[serde(skip)]
    pub extents: Vec<Extent>,
}

/// Plage de secteurs absolus (bornes incluses) et sa durée de lecture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    pub first: u64,
    pub last: u64,
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioStream {
    /// Numéro logique de la piste dans le VTS (0…7).
    pub index: u32,
    pub language: Option<String>,
    pub codec: AudioCodec,
    pub channels: u32,
    pub sample_rate: u32,
    pub purpose: StreamPurpose,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubtitleStream {
    pub index: u32,
    pub language: Option<String>,
    pub purpose: StreamPurpose,
    /// Identifiant MPEG du flux à lire pour l'aspect du titre (0x20 + n° physique :
    /// variante « wide » en 16:9, « 4:3 » sinon). C'est l'`id` exposé par ffmpeg.
    pub stream_id: u32,
}

impl DvdTitle {
    /// Assemble un titre ; `None` si ses références PTT/PGC sont invalides.
    pub fn build(index: u32, entry: &TitleEntry, vts: &Vts) -> Option<Self> {
        let ptts = vts.ptt.get(usize::from(entry.vts_ttn).checked_sub(1)?)?;
        // PGC utilisés par le titre, dans l'ordre, sans doublon.
        let mut pgcns: Vec<u16> = Vec::new();
        for p in ptts {
            if !pgcns.contains(&p.pgcn) {
                pgcns.push(p.pgcn);
            }
        }
        let pgcs = pgcns
            .iter()
            .map(|n| vts.pgcs.get(usize::from(*n).checked_sub(1)?))
            .collect::<Option<Vec<_>>>()?;
        let first = pgcs.first()?;
        let played: Vec<_> = pgcs
            .iter()
            .flat_map(|p| p.cells.iter())
            .filter(|c| !c.is_secondary_angle())
            .collect();
        let cells: Vec<(u32, u32)> = played
            .iter()
            .map(|c| (c.first_sector, c.last_sector))
            .collect();
        let base = u64::from(entry.vts_start_sector) + u64::from(vts.vobs_sector);
        let extents = played
            .iter()
            .map(|c| Extent {
                first: base + u64::from(c.first_sector),
                last: base + u64::from(c.last_sector.max(c.first_sector)),
                duration_secs: c.duration_secs,
            })
            .collect();
        let size_bytes = cells
            .iter()
            .map(|(a, b)| u64::from(b.saturating_sub(*a)) + 1)
            .sum::<u64>()
            * 2048;
        let audio_streams = vts
            .audio
            .iter()
            .enumerate()
            .filter(|(i, _)| first.audio_available(*i))
            .map(|(i, a)| AudioStream {
                index: i as u32,
                language: a.language.clone(),
                codec: a.codec,
                channels: a.channels.into(),
                sample_rate: a.sample_rate,
                purpose: a.purpose,
            })
            .collect();
        let subtitle_streams = vts
            .subpictures
            .iter()
            .enumerate()
            .filter(|(i, _)| first.subp_available(*i))
            .map(|(i, s)| {
                let ctrl = first.subp_control[i];
                let physical = match vts.video.aspect {
                    Aspect::Ratio16x9 => (ctrl >> 16) & 0x1F,
                    Aspect::Ratio4x3 => (ctrl >> 24) & 0x1F,
                };
                SubtitleStream {
                    index: i as u32,
                    language: s.language.clone(),
                    purpose: s.purpose,
                    stream_id: 0x20 | physical,
                }
            })
            .collect();
        Some(Self {
            index,
            vts: entry.vts,
            vts_ttn: entry.vts_ttn,
            duration_secs: pgcs.iter().map(|p| p.duration_secs).sum(),
            chapters: entry.chapters.into(),
            angles: entry.angles,
            video: vts.video,
            audio_streams,
            subtitle_streams,
            cells,
            size_bytes,
            extents,
        })
    }

    /// Nombre de retours en arrière dans la séquence de secteurs : un titre
    /// légitime lit le disque de façon (quasi) monotone.
    pub fn backward_jumps(&self) -> usize {
        self.cells.windows(2).filter(|w| w[1].0 < w[0].1).count()
    }
}

/// `5025.4` → `1:23:45`.
pub fn format_duration(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}
