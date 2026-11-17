//! Parseur IFO (VMG et VTS) en Rust pur. Offsets d'après `dvdread/ifo_types.h`.
//!
//! Toutes les lectures sont bornées : des données tronquées ou corrompues
//! produisent une [`IfoError`], jamais une panique.

use serde::Serialize;

const SECTOR: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IfoError {
    #[error("signature invalide (attendu {0})")]
    BadMagic(&'static str),
    #[error("données tronquées à l'offset {0:#x}")]
    Truncated(usize),
    #[error("valeur incohérente : {0}")]
    Invalid(String),
}

type R<T> = Result<T, IfoError>;

/// Lecture big-endian bornée.
struct Buf<'a>(&'a [u8]);

impl Buf<'_> {
    fn slice(&self, at: usize, len: usize) -> R<&[u8]> {
        at.checked_add(len)
            .and_then(|end| self.0.get(at..end))
            .ok_or(IfoError::Truncated(at))
    }
    fn u8(&self, at: usize) -> R<u8> {
        self.0.get(at).copied().ok_or(IfoError::Truncated(at))
    }
    fn u16(&self, at: usize) -> R<u16> {
        let b = self.slice(at, 2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&self, at: usize) -> R<u32> {
        let b = self.slice(at, 4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// Pointeur en secteurs → offset en octets.
    fn sector_ptr(&self, at: usize) -> R<usize> {
        let s = self.u32(at)? as usize;
        s.checked_mul(SECTOR)
            .filter(|o| *o < self.0.len())
            .ok_or_else(|| IfoError::Invalid(format!("pointeur de secteur {s} hors fichier")))
    }
}

// ---------------------------------------------------------------- VMG

/// Entrée de `TT_SRPT` (un titre du disque).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleEntry {
    pub angles: u8,
    pub chapters: u16,
    pub vts: u8,
    pub vts_ttn: u8,
    /// Premier secteur du VTS (`VTS_xx_0.IFO`) sur le disque.
    pub vts_start_sector: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vmg {
    pub nr_title_sets: u16,
    pub titles: Vec<TitleEntry>,
}

pub fn parse_vmg(data: &[u8]) -> R<Vmg> {
    let b = Buf(data);
    if b.slice(0, 12)? != b"DVDVIDEO-VMG" {
        return Err(IfoError::BadMagic("DVDVIDEO-VMG"));
    }
    let nr_title_sets = b.u16(0x3E)?;
    let tt = b.sector_ptr(0xC4)?;
    let n = b.u16(tt)? as usize;
    let mut titles = Vec::with_capacity(n.min(99));
    for i in 0..n {
        let o = tt + 8 + i * 12;
        titles.push(TitleEntry {
            angles: b.u8(o + 1)?,
            chapters: b.u16(o + 2)?,
            vts: b.u8(o + 6)?,
            vts_ttn: b.u8(o + 7)?,
            vts_start_sector: b.u32(o + 8)?,
        });
    }
    Ok(Vmg {
        nr_title_sets,
        titles,
    })
}

// ---------------------------------------------------------------- Attributs

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum VideoStandard {
    Ntsc,
    Pal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Aspect {
    #[serde(rename = "4:3")]
    Ratio4x3,
    #[serde(rename = "16:9")]
    Ratio16x9,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct VideoAttr {
    pub mpeg_version: u8,
    pub standard: VideoStandard,
    pub aspect: Aspect,
    pub width: u32,
    pub height: u32,
    pub letterboxed: bool,
    pub film_mode: bool,
}

impl VideoAttr {
    pub fn fps(&self) -> f64 {
        match self.standard {
            VideoStandard::Pal => 25.0,
            VideoStandard::Ntsc => 30000.0 / 1001.0,
        }
    }
}

fn parse_video_attr(b0: u8, b1: u8) -> VideoAttr {
    let standard = if (b0 >> 4) & 3 == 1 {
        VideoStandard::Pal
    } else {
        VideoStandard::Ntsc
    };
    let aspect = if (b0 >> 2) & 3 == 3 {
        Aspect::Ratio16x9
    } else {
        Aspect::Ratio4x3
    };
    let full_h = if standard == VideoStandard::Pal {
        576
    } else {
        480
    };
    let (width, height) = match (b1 >> 2) & 3 {
        0 => (720, full_h),
        1 => (704, full_h),
        2 => (352, full_h),
        _ => (352, full_h / 2),
    };
    VideoAttr {
        mpeg_version: ((b0 >> 6) & 3) + 1,
        standard,
        aspect,
        width,
        height,
        letterboxed: b1 & 0x02 != 0,
        film_mode: b1 & 0x01 != 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioCodec {
    Ac3,
    Mpeg1,
    Mpeg2,
    Lpcm,
    Dts,
    Unknown,
}

impl std::fmt::Display for AudioCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Ac3 => "AC-3",
            Self::Mpeg1 | Self::Mpeg2 => "MPEG",
            Self::Lpcm => "LPCM",
            Self::Dts => "DTS",
            Self::Unknown => "?",
        })
    }
}

/// Nature d'une piste audio ou de sous-titres (`code_extension`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamPurpose {
    Normal,
    Commentary,
    VisuallyImpaired,
    Forced,
    Captions,
    Children,
    Unspecified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AudioAttr {
    pub codec: AudioCodec,
    pub channels: u8,
    pub sample_rate: u32,
    pub language: Option<String>,
    pub purpose: StreamPurpose,
}

fn lang(lang_type: bool, hi: u8, lo: u8) -> Option<String> {
    (lang_type && hi.is_ascii_alphabetic() && lo.is_ascii_alphabetic())
        .then(|| format!("{}{}", hi as char, lo as char).to_ascii_lowercase())
}

fn parse_audio_attr(a: &[u8]) -> AudioAttr {
    let codec = match a[0] >> 5 {
        0 => AudioCodec::Ac3,
        2 => AudioCodec::Mpeg1,
        3 => AudioCodec::Mpeg2,
        4 => AudioCodec::Lpcm,
        6 => AudioCodec::Dts,
        _ => AudioCodec::Unknown,
    };
    let purpose = match a[5] {
        1 => StreamPurpose::Normal,
        2 => StreamPurpose::VisuallyImpaired,
        3 | 4 => StreamPurpose::Commentary,
        _ => StreamPurpose::Unspecified,
    };
    AudioAttr {
        codec,
        channels: (a[1] & 7) + 1,
        sample_rate: if (a[1] >> 4) & 3 == 1 { 96_000 } else { 48_000 },
        language: lang((a[0] >> 2) & 3 == 1, a[2], a[3]),
        purpose,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubpAttr {
    pub language: Option<String>,
    pub purpose: StreamPurpose,
}

fn parse_subp_attr(s: &[u8]) -> SubpAttr {
    let purpose = match s[5] {
        1 | 2 => StreamPurpose::Normal,
        3 | 7 => StreamPurpose::Children,
        5 | 6 => StreamPurpose::Captions,
        9 => StreamPurpose::Forced,
        13..=15 => StreamPurpose::Commentary,
        _ => StreamPurpose::Unspecified,
    };
    SubpAttr {
        language: lang(s[0] & 3 == 1, s[2], s[3]),
        purpose,
    }
}

// ---------------------------------------------------------------- VTS

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub block_mode: u8,
    pub block_type: u8,
    /// Secteurs relatifs au début de `VTSTT_VOBS`.
    pub first_sector: u32,
    pub last_sector: u32,
    /// Durée de lecture de la cellule.
    pub duration_secs: f64,
}

impl Cell {
    /// Cellule appartenant à un angle autre que le premier d'un bloc d'angles.
    pub fn is_secondary_angle(&self) -> bool {
        // block_type 1 = bloc d'angles ; block_mode 1 = première cellule du bloc.
        self.block_type == 1 && self.block_mode != 1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pgc {
    pub duration_secs: f64,
    pub nr_programs: u8,
    pub audio_control: [u16; 8],
    pub subp_control: [u32; 32],
    pub cells: Vec<Cell>,
}

impl Pgc {
    pub fn audio_available(&self, i: usize) -> bool {
        self.audio_control.get(i).is_some_and(|c| c & 0x8000 != 0)
    }
    pub fn subp_available(&self, i: usize) -> bool {
        self.subp_control
            .get(i)
            .is_some_and(|c| c & 0x8000_0000 != 0)
    }
}

/// Entrée de `VTS_PTT_SRPT` : chapitre → (PGC, programme), numérotés à partir de 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ptt {
    pub pgcn: u16,
    pub pgn: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vts {
    pub video: VideoAttr,
    pub audio: Vec<AudioAttr>,
    pub subpictures: Vec<SubpAttr>,
    /// Chapitres de chaque titre du VTS (indexé par `vts_ttn - 1`).
    pub ptt: Vec<Vec<Ptt>>,
    pub pgcs: Vec<Pgc>,
    /// Début de `VTSTT_VOBS` (VTS_xx_1.VOB), relatif au début du VTS.
    pub vobs_sector: u32,
}

/// Durée BCD `hh mm ss ff` (2 bits de poids fort de `ff` : cadence).
pub fn bcd_time(b: [u8; 4]) -> f64 {
    let bcd = |v: u8| ((v >> 4) * 10 + (v & 0x0F)) as f64;
    let fps = match b[3] >> 6 {
        1 => 25.0,
        3 => 30000.0 / 1001.0,
        _ => 25.0,
    };
    let frames = (((b[3] >> 4) & 3) * 10 + (b[3] & 0x0F)) as f64;
    bcd(b[0]) * 3600.0 + bcd(b[1]) * 60.0 + bcd(b[2]) + frames / fps
}

pub fn parse_vts(data: &[u8]) -> R<Vts> {
    let b = Buf(data);
    if b.slice(0, 12)? != b"DVDVIDEO-VTS" {
        return Err(IfoError::BadMagic("DVDVIDEO-VTS"));
    }
    let video = parse_video_attr(b.u8(0x200)?, b.u8(0x201)?);
    let nr_audio = (b.u8(0x203)? as usize).min(8);
    let audio = (0..nr_audio)
        .map(|i| b.slice(0x204 + i * 8, 8).map(parse_audio_attr))
        .collect::<R<Vec<_>>>()?;
    let nr_subp = (b.u8(0x255)? as usize).min(32);
    let subpictures = (0..nr_subp)
        .map(|i| b.slice(0x256 + i * 6, 6).map(parse_subp_attr))
        .collect::<R<Vec<_>>>()?;

    let ptt = parse_ptt_srpt(&b, b.sector_ptr(0xC8)?)?;
    let pgcs = parse_pgcit(&b, b.sector_ptr(0xCC)?)?;
    let vobs_sector = b.u32(0xC4)?;
    Ok(Vts {
        vobs_sector,
        video,
        audio,
        subpictures,
        ptt,
        pgcs,
    })
}

fn parse_ptt_srpt(b: &Buf, base: usize) -> R<Vec<Vec<Ptt>>> {
    let n = b.u16(base)? as usize;
    // Certains disques ont un last_byte faux : on le borne aux données.
    let last_byte = b.u32(base + 4)? as usize;
    let end = (base + last_byte + 1).min(b.0.len());
    let offsets = (0..n)
        .map(|i| b.u32(base + 8 + i * 4).map(|o| base + o as usize))
        .collect::<R<Vec<_>>>()?;
    let mut titles = Vec::with_capacity(n);
    for (i, &start) in offsets.iter().enumerate() {
        // Comme libdvdread : taille négative → 0, reste de division ignoré.
        let stop = offsets
            .get(i + 1)
            .copied()
            .unwrap_or(end)
            .min(end)
            .max(start);
        let count = (stop - start) / 4;
        let entries = (0..count)
            .map(|k| start + k * 4)
            .map(|o| {
                Ok(Ptt {
                    pgcn: b.u16(o)?,
                    pgn: b.u16(o + 2)?,
                })
            })
            .collect::<R<Vec<_>>>()?;
        titles.push(entries);
    }
    Ok(titles)
}

fn parse_pgcit(b: &Buf, base: usize) -> R<Vec<Pgc>> {
    let n = b.u16(base)? as usize;
    (0..n)
        .map(|i| {
            let start = b.u32(base + 8 + i * 8 + 4)? as usize;
            parse_pgc(b, base + start)
        })
        .collect()
}

fn parse_pgc(b: &Buf, o: usize) -> R<Pgc> {
    let nr_programs = b.u8(o + 2)?;
    let nr_cells = b.u8(o + 3)? as usize;
    let t = b.slice(o + 4, 4)?;
    let duration_secs = bcd_time([t[0], t[1], t[2], t[3]]);
    let mut audio_control = [0u16; 8];
    for (i, c) in audio_control.iter_mut().enumerate() {
        *c = b.u16(o + 0x0C + i * 2)?;
    }
    let mut subp_control = [0u32; 32];
    for (i, c) in subp_control.iter_mut().enumerate() {
        *c = b.u32(o + 0x1C + i * 4)?;
    }
    let cell_off = b.u16(o + 0xE8)? as usize;
    let mut cells = Vec::with_capacity(nr_cells);
    if nr_cells > 0 {
        if cell_off == 0 {
            return Err(IfoError::Invalid("PGC sans table de cellules".into()));
        }
        for i in 0..nr_cells {
            let c = o + cell_off + i * 24;
            let cat = b.u8(c)?;
            cells.push(Cell {
                block_mode: cat >> 6,
                block_type: (cat >> 4) & 3,
                first_sector: b.u32(c + 8)?,
                last_sector: b.u32(c + 20)?,
                duration_secs: bcd_time([b.u8(c + 4)?, b.u8(c + 5)?, b.u8(c + 6)?, b.u8(c + 7)?]),
            });
        }
    }
    Ok(Pgc {
        duration_secs,
        nr_programs,
        audio_control,
        subp_control,
        cells,
    })
}

// ---------------------------------------------------------------- Générateur de test

/// Construction d'IFO synthétiques pour les tests (ici et dans les crates
/// dépendantes via la feature de test interne).
#[cfg(test)]
pub(crate) mod build {
    use super::SECTOR;

    pub struct PgcSpec {
        /// Durée `hh, mm, ss, frames` ; cadence PAL.
        pub time: (u8, u8, u8, u8),
        /// (premier secteur, dernier secteur, block_type, block_mode)
        pub cells: Vec<(u32, u32, u8, u8)>,
        pub audio_available: Vec<bool>,
        pub subp_available: Vec<bool>,
    }

    fn put16(v: &mut [u8], at: usize, x: u16) {
        v[at..at + 2].copy_from_slice(&x.to_be_bytes());
    }
    fn put32(v: &mut [u8], at: usize, x: u32) {
        v[at..at + 4].copy_from_slice(&x.to_be_bytes());
    }
    fn bcd(x: u8) -> u8 {
        ((x / 10) << 4) | (x % 10)
    }

    /// `titles` : (angles, chapitres, vts, vts_ttn).
    pub fn vmg(titles: &[(u8, u16, u8, u8)], nr_vts: u16) -> Vec<u8> {
        let mut v = vec![0u8; SECTOR * 2];
        v[..12].copy_from_slice(b"DVDVIDEO-VMG");
        put16(&mut v, 0x3E, nr_vts);
        put32(&mut v, 0xC4, 1);
        let tt = SECTOR;
        put16(&mut v, tt, titles.len() as u16);
        put32(&mut v, tt + 4, (8 + titles.len() * 12 - 1) as u32);
        for (i, &(angles, chapters, vts, ttn)) in titles.iter().enumerate() {
            let o = tt + 8 + i * 12;
            v[o + 1] = angles;
            put16(&mut v, o + 2, chapters);
            v[o + 6] = vts;
            v[o + 7] = ttn;
            put32(&mut v, o + 8, u32::from(vts) * 10_000);
        }
        v
    }

    /// `audio` : (format 3 bits, canaux-1, langue) ; `subs` : langues ;
    /// `ptt` : chapitres (pgcn, pgn) par titre du VTS.
    pub fn vts(
        video: (u8, u8),
        audio: &[(u8, u8, &str)],
        subs: &[&str],
        ptt: &[Vec<(u16, u16)>],
        pgcs: &[PgcSpec],
    ) -> Vec<u8> {
        let mut v = vec![0u8; SECTOR * 8];
        v[..12].copy_from_slice(b"DVDVIDEO-VTS");
        put32(&mut v, 0xC8, 1);
        put32(&mut v, 0xCC, 2);
        put32(&mut v, 0xC4, 50);
        v[0x200] = video.0;
        v[0x201] = video.1;
        v[0x203] = audio.len() as u8;
        for (i, (fmt, ch, l)) in audio.iter().enumerate() {
            let o = 0x204 + i * 8;
            v[o] = (fmt << 5) | (1 << 2);
            v[o + 1] = *ch;
            v[o + 2..o + 4].copy_from_slice(l.as_bytes());
            v[o + 5] = 1;
        }
        v[0x255] = subs.len() as u8;
        for (i, l) in subs.iter().enumerate() {
            let o = 0x256 + i * 6;
            v[o] = 1;
            v[o + 2..o + 4].copy_from_slice(l.as_bytes());
        }
        // VTS_PTT_SRPT (secteur 1)
        let base = SECTOR;
        put16(&mut v, base, ptt.len() as u16);
        let mut off = 8 + ptt.len() * 4;
        for (i, t) in ptt.iter().enumerate() {
            put32(&mut v, base + 8 + i * 4, off as u32);
            for (j, &(pgcn, pgn)) in t.iter().enumerate() {
                put16(&mut v, base + off + j * 4, pgcn);
                put16(&mut v, base + off + j * 4 + 2, pgn);
            }
            off += t.len() * 4;
        }
        put32(&mut v, base + 4, (off - 1) as u32);
        // VTS_PGCIT (secteur 2…)
        let base = SECTOR * 2;
        put16(&mut v, base, pgcs.len() as u16);
        let mut off = 8 + pgcs.len() * 8;
        for (i, p) in pgcs.iter().enumerate() {
            put32(&mut v, base + 8 + i * 8 + 4, off as u32);
            let o = base + off;
            v[o + 2] = p.cells.len() as u8;
            v[o + 3] = p.cells.len() as u8;
            v[o + 4] = bcd(p.time.0);
            v[o + 5] = bcd(p.time.1);
            v[o + 6] = bcd(p.time.2);
            v[o + 7] = 0x40 | bcd(p.time.3);
            for (k, a) in p.audio_available.iter().enumerate() {
                if *a {
                    put16(&mut v, o + 0x0C + k * 2, 0x8000 | ((k as u16) << 8));
                }
            }
            for (k, a) in p.subp_available.iter().enumerate() {
                if *a {
                    put32(&mut v, o + 0x1C + k * 4, 0x8000_0000 | ((k as u32) << 24));
                }
            }
            let cell_off = 0xEC + p.cells.len();
            put16(&mut v, o + 0xE8, cell_off as u16);
            for (k, &(first, last, btype, bmode)) in p.cells.iter().enumerate() {
                let c = o + cell_off + k * 24;
                v[c] = (bmode << 6) | (btype << 4);
                put32(&mut v, c + 4, (bcd(k as u8 + 1) as u32) << 16);
                put32(&mut v, c + 8, first);
                put32(&mut v, c + 20, last);
            }
            off += cell_off + p.cells.len() * 24;
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::build::*;
    use super::*;

    fn sample_vts() -> Vec<u8> {
        vts(
            // MPEG-2, PAL, 16:9 ; 720x576
            (0b0101_1100, 0),
            &[(0, 5, "fr"), (6, 5, "en"), (4, 1, "de")],
            &["fr", "en"],
            &[vec![(1, 1), (1, 2), (1, 3)], vec![(2, 1)]],
            &[
                PgcSpec {
                    time: (1, 48, 30, 12),
                    cells: vec![(0, 999, 0, 0), (1000, 1999, 0, 0)],
                    audio_available: vec![true, true, false],
                    subp_available: vec![true, false],
                },
                PgcSpec {
                    time: (0, 2, 0, 0),
                    cells: vec![(5000, 5100, 0, 0)],
                    audio_available: vec![true],
                    subp_available: vec![],
                },
            ],
        )
    }

    #[test]
    fn parses_vmg_titles() {
        let v = parse_vmg(&vmg(&[(1, 12, 1, 1), (2, 1, 1, 2)], 1)).unwrap();
        assert_eq!(v.nr_title_sets, 1);
        assert_eq!(
            v.titles,
            [
                TitleEntry {
                    angles: 1,
                    chapters: 12,
                    vts: 1,
                    vts_ttn: 1,
                    vts_start_sector: 10_000,
                },
                TitleEntry {
                    angles: 2,
                    chapters: 1,
                    vts: 1,
                    vts_ttn: 2,
                    vts_start_sector: 10_000,
                },
            ]
        );
    }

    #[test]
    fn parses_vts_attributes() {
        let v = parse_vts(&sample_vts()).unwrap();
        assert_eq!(v.video.standard, VideoStandard::Pal);
        assert_eq!(v.video.aspect, Aspect::Ratio16x9);
        assert_eq!((v.video.width, v.video.height), (720, 576));
        assert_eq!(v.video.mpeg_version, 2);
        assert_eq!(v.audio.len(), 3);
        assert_eq!(v.audio[0].codec, AudioCodec::Ac3);
        assert_eq!(v.audio[0].channels, 6);
        assert_eq!(v.audio[0].language.as_deref(), Some("fr"));
        assert_eq!(v.audio[1].codec, AudioCodec::Dts);
        assert_eq!(v.audio[2].codec, AudioCodec::Lpcm);
        assert_eq!(v.audio[2].channels, 2);
        assert_eq!(v.subpictures[1].language.as_deref(), Some("en"));
    }

    #[test]
    fn parses_ptt_and_pgc() {
        let v = parse_vts(&sample_vts()).unwrap();
        assert_eq!(v.ptt.len(), 2);
        assert_eq!(v.ptt[0].len(), 3);
        assert_eq!(v.ptt[0][2], Ptt { pgcn: 1, pgn: 3 });
        assert_eq!(v.pgcs.len(), 2);
        let p = &v.pgcs[0];
        assert!((p.duration_secs - (6510.0 + 12.0 / 25.0)).abs() < 1e-9);
        assert_eq!(p.cells.len(), 2);
        assert_eq!(p.cells[1].first_sector, 1000);
        assert_eq!(p.cells[1].last_sector, 1999);
        assert_eq!(p.cells[1].duration_secs, 120.0, "2e cellule : 2 min");
        assert_eq!(v.vobs_sector, 50);
        assert!(p.audio_available(0) && p.audio_available(1) && !p.audio_available(2));
        assert!(p.subp_available(0) && !p.subp_available(1));
    }

    #[test]
    fn bcd_ntsc() {
        // 00:01:00, 15 images à 29,97
        let t = bcd_time([0x00, 0x01, 0x00, 0xC0 | 0x15]);
        assert!((t - (60.0 + 15.0 * 1001.0 / 30000.0)).abs() < 1e-9);
    }

    #[test]
    fn rejects_bad_magic_and_truncation() {
        assert_eq!(parse_vmg(&[0; 16]), Err(IfoError::BadMagic("DVDVIDEO-VMG")));
        let full = sample_vts();
        for len in [0, 11, 0x100, 0x210, 2048, 2060, 4100, 4400] {
            assert!(parse_vts(&full[..len]).is_err(), "longueur {len}");
        }
    }

    /// Fuzz léger : aucune entrée ne doit provoquer de panique.
    #[test]
    fn never_panics_on_garbage() {
        let base = sample_vts();
        let vmg_base = vmg(&[(1, 3, 1, 1)], 1);
        let mut seed: u32 = 0x1234_5678;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for _ in 0..2000 {
            let mut v = base.clone();
            let mut m = vmg_base.clone();
            for _ in 0..16 {
                let i = rnd() as usize % v.len();
                v[i] = rnd() as u8;
                let j = rnd() as usize % m.len();
                m[j] = rnd() as u8;
            }
            let cut = rnd() as usize % (v.len() + 1);
            let _ = parse_vts(&v[..cut]);
            let _ = parse_vts(&v);
            let _ = parse_vmg(&m);
        }
    }
}
