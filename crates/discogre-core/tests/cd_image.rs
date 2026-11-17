//! Rip CD de bout en bout sur une image CUE/BIN générée (cd-paranoia de
//! libcdio lit les images). Ignoré si cd-paranoia, flac ou ffmpeg manquent.

use discogre_cd::Toc;
use discogre_config::Config;
use discogre_core::cd::{CdJob, rip_cd};
use discogre_core::{CancelToken, FnSink, ProgressEvent, run_job};
use discogre_metadata::AlbumMetadata;
use std::process::Command;
use std::sync::{Arc, Mutex};

fn have(tool: &str) -> bool {
    discogre_process::which(tool).is_some()
}

#[test]
fn rips_cue_bin_image_to_tagged_flac() {
    if !["cd-paranoia", "flac", "metaflac", "ffmpeg"]
        .iter()
        .all(|t| have(t))
    {
        eprintln!("outils absents : test ignoré");
        return;
    }
    let root = std::env::temp_dir().join(format!("discogre-cdimg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    // 2 pistes : 4 s (300 secteurs) + 3 s (225 secteurs).
    let bin = root.join("disc.bin");
    let st = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=4:sample_rate=44100",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=660:duration=3:sample_rate=44100",
        ])
        .args([
            "-filter_complex",
            "[0][1]concat=n=2:v=0:a=1,aformat=channel_layouts=stereo",
        ])
        .args(["-f", "s16le", "-c:a", "pcm_s16le"])
        .arg(&bin)
        .status()
        .unwrap();
    assert!(st.success());
    let cue = root.join("disc.cue");
    std::fs::write(
        &cue,
        "FILE \"disc.bin\" BINARY\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    INDEX 01 00:04:00\n",
    )
    .unwrap();

    let mut config = Config::default();
    config.general.output_dir = root.join("out");
    config.general.temp_dir = root.join("tmp");
    config.cd.read_offset = Some(0);
    config.cd.accuraterip = false;
    config.metadata.cover_art = false;
    let mut album = AlbumMetadata::unknown(&[1, 2]);
    album.artist = "Testeur".into();
    album.title = "Image: CUE".into();
    album.tracks[1].title = "Deuxième".into();
    let job = CdJob {
        device: cue.clone(),
        drive_name: "image".into(),
        toc: Toc::from_offsets(1, &[0, 300], 525, &[]),
        musicbrainz_id: "TEST".into(),
        album,
        tracks: vec![1, 2],
        config: config.clone(),
        eject: false,
    };
    let events = Arc::new(Mutex::new(Vec::new()));
    let ev = events.clone();
    let sink = FnSink(move |e: ProgressEvent| ev.lock().unwrap().push(e));
    let dir = run_job(
        &config.general.temp_dir,
        &sink,
        &CancelToken::new(),
        |ctx, work| rip_cd(&job, ctx, work),
    )
    .unwrap();

    assert_eq!(dir, root.join("out/Testeur/Image- CUE"));
    let t2 = dir.join("02 - Deuxième.flac");
    assert!(dir.join("01 - Piste 1.flac").exists());
    assert!(t2.exists());
    let tags = Command::new("metaflac")
        .arg("--export-tags-to=-")
        .arg(&t2)
        .output()
        .unwrap();
    let tags = String::from_utf8_lossy(&tags.stdout);
    assert!(tags.contains("TITLE=Deuxième"), "{tags}");
    assert!(tags.contains("TRACKNUMBER=2"), "{tags}");
    assert!(tags.contains("ALBUM=Image: CUE"), "{tags}");
    // Contenu audio identique à la source (CRC32 du journal = CRC32 des octets de la piste 2).
    let raw = std::fs::read(&bin).unwrap();
    let expected = crc32fast::hash(&raw[300 * 2352..525 * 2352]);
    let log = std::fs::read_to_string(dir.join("rip.log")).unwrap();
    assert!(log.contains(&format!("{expected:08X}")), "{log}");
    let cue_out = std::fs::read_to_string(dir.join("Image- CUE.cue")).unwrap();
    assert!(
        cue_out.contains("FILE \"02 - Deuxième.flac\" WAVE"),
        "{cue_out}"
    );
    // Temporaires supprimés, progression émise.
    assert_eq!(std::fs::read_dir(root.join("tmp")).unwrap().count(), 0);
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, ProgressEvent::Progress { total, .. } if *total == 525))
    );
    std::fs::remove_dir_all(&root).unwrap();
}
