//! Cue sheet et journal de rip.

use super::{CdJob, TrackRip};
use discogre_metadata::AlbumMetadata;
use std::fmt::Write;
use std::path::Path;

fn quote(s: &str) -> String {
    s.replace('"', "'")
}

/// Cue sheet multi-fichiers (un FICHIER par piste, pré-gaps inclus dans la piste précédente).
pub fn cue_sheet(album: &AlbumMetadata, rips: &[TrackRip], album_dir: &Path) -> String {
    let mut s = String::new();
    if let Some(y) = album.year {
        let _ = writeln!(s, "REM DATE {y}");
    }
    let _ = writeln!(s, "PERFORMER \"{}\"", quote(&album.artist));
    let _ = writeln!(s, "TITLE \"{}\"", quote(&album.title));
    for r in rips {
        let Some(out) = &r.output else { continue };
        let file = out
            .strip_prefix(album_dir)
            .unwrap_or(out)
            .to_string_lossy()
            .into_owned();
        let kind = if file.ends_with(".flac") {
            "WAVE"
        } else {
            "MP3"
        };
        let _ = writeln!(s, "FILE \"{}\" {kind}", quote(&file));
        let _ = writeln!(s, "  TRACK {:02} AUDIO", r.number);
        let t = album.track(r.number);
        let title = t
            .map(|t| t.title.clone())
            .unwrap_or_else(|| format!("Piste {}", r.number));
        let _ = writeln!(s, "    TITLE \"{}\"", quote(&title));
        let performer = t
            .and_then(|t| t.artist.clone())
            .unwrap_or_else(|| album.artist.clone());
        let _ = writeln!(s, "    PERFORMER \"{}\"", quote(&performer));
        let _ = writeln!(s, "    INDEX 01 00:00:00");
    }
    s
}

/// Journal lisible du rip (lecteur, réglages, sommes, résultats AccurateRip).
pub fn rip_log(job: &CdJob, rips: &[TrackRip], offset: i32) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "discogre {} — journal de rip CD",
        env!("CARGO_PKG_VERSION")
    );
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "Album         : {} — {}",
        job.album.artist, job.album.title
    );
    let _ = writeln!(s, "Lecteur       : {}", job.drive_name);
    let _ = writeln!(s, "Offset        : {offset:+}");
    let _ = writeln!(s, "Paranoia      : {:?}", job.config.cd.paranoia_mode);
    let _ = writeln!(s, "MusicBrainz   : {}", job.musicbrainz_id);
    let (id1, id2) = job.toc.accuraterip_ids();
    let _ = writeln!(
        s,
        "AccurateRip   : {id1:08x}-{id2:08x}-{:08x}",
        job.toc.freedb_id()
    );
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "Piste  CRC32     AR v1     AR v2     Incidents  AccurateRip"
    );
    for r in rips {
        let ar = match &r.accuraterip {
            Some(a) => match a.ar_confidence {
                Some(c) => format!("{} (confiance {c})", a.status),
                None => a.status.to_string(),
            },
            None => "non vérifié".into(),
        };
        let incidents = if r.skips + r.scratches == 0 {
            "aucun".to_string()
        } else {
            format!("{}s/{}r", r.skips, r.scratches)
        };
        let _ = writeln!(
            s,
            "{:>5}  {:08X}  {:08X}  {:08X}  {incidents:<9}  {ar}",
            r.number, r.crc32, r.ar_v1, r.ar_v2
        );
    }
    let ok = rips
        .iter()
        .filter(|r| {
            r.accuraterip
                .as_ref()
                .is_some_and(|a| a.ar_confidence.is_some())
        })
        .count();
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "{ok}/{} piste(s) confirmée(s) par AccurateRip",
        rips.len()
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn rip(n: u32, out: &str) -> TrackRip {
        TrackRip {
            number: n,
            crc32: 0xDEADBEEF,
            ar_v1: 1,
            ar_v2: 2,
            skips: 0,
            scratches: 0,
            accuraterip: None,
            output: Some(PathBuf::from(out)),
        }
    }

    #[test]
    fn cue_lists_files_relative_to_album() {
        let mut album = AlbumMetadata::unknown(&[1, 2]);
        album.title = "Le \"Best\"".into();
        let cue = cue_sheet(
            &album,
            &[
                rip(1, "/m/A/01 - Piste 1.flac"),
                rip(2, "/m/A/02 - Piste 2.flac"),
            ],
            Path::new("/m/A"),
        );
        assert!(cue.contains("TITLE \"Le 'Best'\""));
        assert!(cue.contains("FILE \"01 - Piste 1.flac\" WAVE\n  TRACK 01 AUDIO"));
        assert!(cue.contains("  TRACK 02 AUDIO\n    TITLE \"Piste 2\""));
        assert_eq!(cue.matches("INDEX 01 00:00:00").count(), 2);
    }
}
