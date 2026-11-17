//! `discogre rip`.

use crate::info::{channels, video_summary};
use crate::progress::CliSink;
use discogre_config::Config;
use discogre_core::dvd::{DvdJob, rip_dvd};
use discogre_core::{Analysis, run_job};
use discogre_dvd::format_duration;
use std::path::Path;
use std::time::Instant;

pub struct RipArgs<'a> {
    pub device: &'a Path,
    pub title: Option<u32>,
    pub tracks: Option<&'a str>,
    pub no_eject: bool,
    pub verbose: bool,
}

pub fn run(config: &Config, args: RipArgs) -> anyhow::Result<()> {
    let started = Instant::now();
    println!("Analyse de {} …", args.device.display());
    let analysis = discogre_core::analyze(args.device)?;
    match analysis {
        Analysis::Dvd(a) => {
            if args.tracks.is_some() {
                eprintln!("⚠ --tracks ignoré pour un DVD (utilisez --title)");
            }
            let title = a.pick(args.title)?;
            if a.selection.obfuscated && args.title.is_none() {
                eprintln!(
                    "⚠ playlists obfusquées probables : titre {} retenu, vérifiez le résultat \
                     (`discogre info` liste les titres)",
                    title.index
                );
            }
            println!(
                "DVD « {} » — titre {} ({}, {} chapitres, {})",
                a.display_name().unwrap_or_else(|| "sans nom".into()),
                title.index,
                format_duration(title.duration_secs),
                title.chapters,
                video_summary(title)
            );
            for s in &title.audio_streams {
                println!(
                    "  audio : {} {} {}",
                    s.language.as_deref().unwrap_or("??"),
                    s.codec,
                    channels(s.channels)
                );
            }
            println!(
                "Profil « {} » : {:?} crf {} ({:?}) → {}",
                config.general.default_profile,
                config.dvd.codec,
                config.dvd.crf,
                config.dvd.speed,
                config.general.output_dir.display()
            );
            let eject = config.general.auto_eject && !args.no_eject;
            let job = DvdJob::new(&a, title, config.clone(), eject);
            let cancel = crate::install_ctrlc();
            let sink = CliSink::new(args.verbose);
            let result = run_job(&config.general.temp_dir, &sink, &cancel, |ctx, work| {
                rip_dvd(&job, ctx, work)
            });
            sink.finish();
            let out = result?;
            let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
            let ratio = if title.size_bytes > 0 {
                format!(
                    " ({:.0} % du titre d'origine)",
                    size as f64 * 100.0 / title.size_bytes as f64
                )
            } else {
                String::new()
            };
            println!(
                "\n✓ Terminé en {} : {}\n  {:.2} Go{ratio}",
                format_duration(started.elapsed().as_secs_f64()),
                out.display(),
                size as f64 / 1e9
            );
        }
    }
    Ok(())
}
