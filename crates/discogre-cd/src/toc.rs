//! Table des matières d'un CD et identifiants dérivés (MusicBrainz, freedb, AccurateRip).

use base64::Engine;
use serde::Serialize;
use sha1::{Digest, Sha1};

/// Décalage standard entre LBA et adresse absolue (2 s de pré-gap).
pub const LBA_OFFSET: u32 = 150;
/// Secteurs par seconde.
pub const SECTORS_PER_SEC: u32 = 75;
/// Écart entre deux sessions d'un CD enrichi (lead-out + lead-in + pré-gap).
pub const SESSION_GAP: u32 = 11_400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Track {
    pub number: u32,
    /// Premier secteur (LBA).
    pub start_lba: u32,
    /// Secteur suivant le dernier de la piste (LBA, exclusif).
    pub end_lba: u32,
    pub is_audio: bool,
}

impl Track {
    pub fn sector_count(&self) -> u32 {
        self.end_lba.saturating_sub(self.start_lba)
    }

    pub fn duration_secs(&self) -> f64 {
        f64::from(self.sector_count()) / f64::from(SECTORS_PER_SEC)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Toc {
    pub tracks: Vec<Track>,
    /// Lead-out du disque (LBA).
    pub leadout_lba: u32,
}

impl Toc {
    /// Construit une TOC à partir des débuts de pistes (LBA), du lead-out et
    /// des numéros des pistes de données. Les fins de pistes sont déduites ;
    /// une piste audio suivie d'une piste de données en seconde session
    /// (CD enrichi) s'arrête `SESSION_GAP` secteurs avant celle-ci.
    pub fn from_offsets(
        first_track: u32,
        starts: &[u32],
        leadout_lba: u32,
        data_tracks: &[u32],
    ) -> Self {
        let mut tracks: Vec<Track> = starts
            .iter()
            .enumerate()
            .map(|(i, &start)| {
                let number = first_track + i as u32;
                Track {
                    number,
                    start_lba: start,
                    end_lba: starts.get(i + 1).copied().unwrap_or(leadout_lba),
                    is_audio: !data_tracks.contains(&number),
                }
            })
            .collect();
        for i in 0..tracks.len().saturating_sub(1) {
            if tracks[i].is_audio && !tracks[i + 1].is_audio && i + 1 == tracks.len() - 1 {
                tracks[i].end_lba = tracks[i + 1].start_lba.saturating_sub(SESSION_GAP);
            }
        }
        Self {
            tracks,
            leadout_lba,
        }
    }

    pub fn audio_tracks(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(|t| t.is_audio)
    }

    pub fn track(&self, number: u32) -> Option<&Track> {
        self.tracks.iter().find(|t| t.number == number)
    }

    pub fn track_count(&self) -> usize {
        self.audio_tracks().count()
    }

    pub fn is_mixed(&self) -> bool {
        self.tracks.iter().any(|t| !t.is_audio)
    }

    pub fn total_duration_secs(&self) -> f64 {
        self.audio_tracks().map(Track::duration_secs).sum()
    }

    /// Fin de la dernière piste audio (lead-out « audio » pour un CD enrichi).
    pub fn audio_leadout_lba(&self) -> u32 {
        self.audio_tracks()
            .last()
            .map(|t| t.end_lba)
            .unwrap_or(self.leadout_lba)
    }

    /// Identifiant de disque MusicBrainz (SHA-1 de la TOC, base64 modifié).
    pub fn musicbrainz_id(&self) -> String {
        let audio: Vec<&Track> = self.audio_tracks().collect();
        let (Some(first), Some(last)) = (audio.first(), audio.last()) else {
            return String::new();
        };
        let mut s = format!("{:02X}{:02X}", first.number, last.number);
        s.push_str(&format!("{:08X}", self.audio_leadout_lba() + LBA_OFFSET));
        for n in 1..=99u32 {
            let off = audio
                .iter()
                .find(|t| t.number == n)
                .map(|t| t.start_lba + LBA_OFFSET)
                .unwrap_or(0);
            s.push_str(&format!("{off:08X}"));
        }
        let digest = Sha1::digest(s.as_bytes());
        base64::engine::general_purpose::STANDARD
            .encode(digest)
            .replace('+', ".")
            .replace('/', "_")
            .replace('=', "-")
    }

    /// TOC au format du paramètre `toc=` de l'API MusicBrainz.
    pub fn musicbrainz_toc(&self) -> String {
        let audio: Vec<&Track> = self.audio_tracks().collect();
        let mut parts = vec![
            audio.first().map(|t| t.number).unwrap_or(1).to_string(),
            audio.last().map(|t| t.number).unwrap_or(0).to_string(),
            (self.audio_leadout_lba() + LBA_OFFSET).to_string(),
        ];
        parts.extend(audio.iter().map(|t| (t.start_lba + LBA_OFFSET).to_string()));
        parts.join("+")
    }

    /// Identifiant freedb/CDDB (toutes les pistes, lead-out réel).
    pub fn freedb_id(&self) -> u32 {
        fn digit_sum(mut n: u32) -> u32 {
            let mut s = 0;
            while n > 0 {
                s += n % 10;
                n /= 10;
            }
            s
        }
        let secs = |lba: u32| (lba + LBA_OFFSET) / SECTORS_PER_SEC;
        let n: u32 = self
            .tracks
            .iter()
            .map(|t| digit_sum(secs(t.start_lba)))
            .sum();
        let first = self.tracks.first().map(|t| secs(t.start_lba)).unwrap_or(0);
        let t = secs(self.leadout_lba).saturating_sub(first);
        ((n % 0xFF) << 24) | (t << 8) | self.tracks.len() as u32
    }

    /// Identifiants AccurateRip (id1, id2) sur les pistes audio.
    pub fn accuraterip_ids(&self) -> (u32, u32) {
        let mut id1: u32 = 0;
        let mut id2: u32 = 0;
        for (i, t) in self.audio_tracks().enumerate() {
            id1 = id1.wrapping_add(t.start_lba);
            id2 = id2.wrapping_add(t.start_lba.max(1).wrapping_mul(i as u32 + 1));
        }
        let leadout = self.audio_leadout_lba();
        id1 = id1.wrapping_add(leadout);
        id2 = id2.wrapping_add(leadout.wrapping_mul(self.track_count() as u32 + 1));
        (id1, id2)
    }

    /// URL du fichier dBAR AccurateRip.
    pub fn accuraterip_url(&self) -> String {
        let (id1, id2) = self.accuraterip_ids();
        format!(
            "http://www.accuraterip.com/accuraterip/{:x}/{:x}/{:x}/dBAR-{:03}-{id1:08x}-{id2:08x}-{:08x}.bin",
            id1 & 0xF,
            (id1 >> 4) & 0xF,
            (id1 >> 8) & 0xF,
            self.track_count(),
            self.freedb_id()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exemple de la documentation MusicBrainz (Disc ID Calculation).
    fn mb_example() -> Toc {
        let abs = [150, 15363, 32314, 46592, 63414, 80489];
        let starts: Vec<u32> = abs.iter().map(|a| a - 150).collect();
        Toc::from_offsets(1, &starts, 95462 - 150, &[])
    }

    #[test]
    fn musicbrainz_doc_vector() {
        let toc = mb_example();
        assert_eq!(toc.musicbrainz_id(), "49HHV7Eb8UKF3aQiNmu1GR8vKTY-");
        assert_eq!(
            toc.musicbrainz_toc(),
            "1+6+95462+150+15363+32314+46592+63414+80489"
        );
    }

    #[test]
    fn freedb_and_accuraterip_ids() {
        let toc = mb_example();
        // freedb : n = Σ chiffres de (2, 204, 430, 621, 845, 1073) = 2+6+7+9+17+11 = 52
        //          t = 1272 - 2 = 1270 → 0x34 04F6 06
        assert_eq!(toc.freedb_id(), 0x3404_F606);
        let (id1, id2) = toc.accuraterip_ids();
        let starts = [0u32, 15213, 32164, 46442, 63264, 80339];
        let leadout = 95312u32;
        assert_eq!(id1, starts.iter().sum::<u32>() + leadout);
        let exp2: u32 = starts
            .iter()
            .enumerate()
            .map(|(i, s)| s.max(&1) * (i as u32 + 1))
            .sum::<u32>()
            + leadout * 7;
        assert_eq!(id2, exp2);
        assert!(
            toc.accuraterip_url()
                .ends_with(&format!("dBAR-006-{id1:08x}-{id2:08x}-3404f606.bin"))
        );
        assert!((toc.total_duration_secs() - 95312.0 / 75.0).abs() < 1e-9);
    }

    #[test]
    fn enhanced_cd_audio_leadout() {
        // 3 pistes audio + 1 piste de données en seconde session.
        let toc = Toc::from_offsets(1, &[0, 20000, 40000, 80000], 120000, &[4]);
        assert!(toc.is_mixed());
        assert_eq!(toc.track_count(), 3);
        assert_eq!(toc.track(3).unwrap().end_lba, 80000 - SESSION_GAP);
        assert_eq!(toc.audio_leadout_lba(), 80000 - SESSION_GAP);
        assert!(
            toc.musicbrainz_toc()
                .starts_with(&format!("1+3+{}+", 80000 - SESSION_GAP + 150))
        );
    }

    #[test]
    fn data_first_mixed_mode() {
        let toc = Toc::from_offsets(1, &[0, 30000, 50000], 70000, &[1]);
        assert_eq!(toc.track_count(), 2);
        assert_eq!(toc.audio_leadout_lba(), 70000);
        assert!(toc.musicbrainz_toc().starts_with("2+3+70150+"));
    }
}
