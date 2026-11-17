//! `discogre info`.

use discogre_config::Config;
use discogre_core::Analysis;
use discogre_core::cd::CdAnalysis;
use discogre_core::dvd::DvdAnalysis;
use discogre_detect::{DiscInfo, SourceKind};
use discogre_dvd::{DvdTitle, format_duration, select::MIN_DURATION_SECS};
use std::path::Path;

pub fn run(device: &Path, config: &Config, json: bool) -> anyhow::Result<()> {
    let analysis = match discogre_core::analyze(device, config) {
        Ok(a) => a,
        // Disque non analysable (Blu-ray, données…) : afficher au moins la détection.
        Err(discogre_core::CoreError::UnsupportedDisc(why)) => {
            let info = DiscInfo::detect(device)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&info)?);
            } else {
                print_header(&info, None);
                println!("\n{why}");
            }
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&analysis)?);
        return Ok(());
    }
    match analysis {
        Analysis::Dvd(a) => print_dvd(&a),
        Analysis::Cd(a) => print_cd(&a),
    }
    Ok(())
}

fn print_header(info: &DiscInfo, name: Option<&str>) {
    let kind = match info.source {
        SourceKind::Drive => "lecteur",
        SourceKind::Image => "image",
        SourceKind::Directory => "dossier",
    };
    println!("Source  : {} ({kind})", info.device_path.display());
    println!("Type    : {}", info.disc_type);
    if let Some(l) = &info.label {
        match name {
            Some(n) => println!("Label   : {l}  →  « {n} »"),
            None => println!("Label   : {l}"),
        }
    }
    if info.size_bytes > 0 {
        println!("Taille  : {:.2} Go", info.size_bytes as f64 / 1e9);
    }
}

pub fn channels(n: u32) -> String {
    match n {
        1 => "1.0".into(),
        2 => "2.0".into(),
        6 => "5.1".into(),
        8 => "7.1".into(),
        n => format!("{n} can."),
    }
}

fn audio_summary(t: &DvdTitle) -> String {
    if t.audio_streams.is_empty() {
        return "—".into();
    }
    t.audio_streams
        .iter()
        .map(|a| {
            format!(
                "{} {} {}",
                a.language.as_deref().unwrap_or("??"),
                a.codec,
                channels(a.channels)
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn subs_summary(t: &DvdTitle) -> String {
    if t.subtitle_streams.is_empty() {
        return "—".into();
    }
    t.subtitle_streams
        .iter()
        .map(|s| s.language.clone().unwrap_or_else(|| "??".into()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn video_summary(t: &DvdTitle) -> String {
    let std = match t.video.standard {
        discogre_dvd::ifo::VideoStandard::Pal => "PAL",
        discogre_dvd::ifo::VideoStandard::Ntsc => "NTSC",
    };
    let aspect = match t.video.aspect {
        discogre_dvd::ifo::Aspect::Ratio16x9 => "16:9",
        discogre_dvd::ifo::Aspect::Ratio4x3 => "4:3",
    };
    format!("{std} {aspect} {}x{}", t.video.width, t.video.height)
}

fn print_dvd(a: &DvdAnalysis) {
    let name = a.display_name();
    let mut info = a.info.clone();
    if info.label.is_none() {
        info.label = a.disc.volume_label.clone();
    }
    print_header(&info, name.as_deref());
    println!();
    println!(
        "  {:>3}  {:>8}  {:>4}  {:>3}  {:<18}  {:<36}  Sous-titres",
        "N°", "Durée", "Chap", "Ang", "Vidéo", "Audio"
    );
    let short = a
        .disc
        .titles
        .iter()
        .filter(|t| t.duration_secs < MIN_DURATION_SECS)
        .count();
    for t in a
        .disc
        .titles
        .iter()
        .filter(|t| t.duration_secs >= MIN_DURATION_SECS)
    {
        let mark = if Some(t.index) == a.selection.main {
            "▶"
        } else {
            " "
        };
        println!(
            "{mark} {:>3}  {:>8}  {:>4}  {:>3}  {:<18}  {:<36}  {}",
            t.index,
            format_duration(t.duration_secs),
            t.chapters,
            t.angles,
            video_summary(t),
            audio_summary(t),
            subs_summary(t)
        );
    }
    if short > 0 {
        println!("  (+ {short} titre(s) de moins d'une minute masqué(s))");
    }
    println!();
    match a.selection.main {
        Some(m) => println!("Titre principal : {m}"),
        None => println!("Aucun titre principal identifié."),
    }
    if a.selection.obfuscated {
        println!(
            "⚠ Playlists obfusquées probables : {} titres de durée quasi identique. \
             Titre {} retenu (lecture la plus linéaire) ; forcez avec `rip --title N` si besoin.",
            a.selection.similar.len(),
            a.selection.main.map(|m| m.to_string()).unwrap_or_default()
        );
    }
    for w in &a.disc.warnings {
        println!("⚠ {w}");
    }
}

fn print_cd(a: &CdAnalysis) {
    print_header(&a.info, None);
    let toc = &a.toc;
    println!(
        "Pistes  : {} audio{} — {}",
        toc.track_count(),
        if toc.is_mixed() { " (+ données)" } else { "" },
        format_duration(toc.total_duration_secs())
    );
    println!("Disc ID : {}", a.musicbrainz_id);
    let album = a.releases.first();
    if let Some(r) = album {
        println!(
            "Album   : {} — {}{}",
            r.artist,
            r.title,
            r.year.map(|y| format!(" ({y})")).unwrap_or_default()
        );
        if a.releases.len() > 1 {
            println!(
                "          ({} éditions trouvées sur MusicBrainz, la première est utilisée)",
                a.releases.len()
            );
        }
    }
    println!();
    for t in toc.audio_tracks() {
        let title = album
            .and_then(|r| r.track(t.number))
            .map(|m| match &m.artist {
                Some(ar) => format!("{} — {ar}", m.title),
                None => m.title.clone(),
            })
            .unwrap_or_default();
        println!(
            "  {:>2}  {:>7}  {title}",
            t.number,
            format_duration(t.duration_secs())
        );
    }
    for w in &a.warnings {
        println!("⚠ {w}");
    }
}
