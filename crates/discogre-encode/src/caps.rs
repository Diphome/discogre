//! Version et fonctionnalités de l'installation ffmpeg.

use discogre_process::{CancelToken, Stream};
use std::process::Command;

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Capabilities {
    /// Ex. `9.0.2` (préfixe `n` retiré).
    pub version: String,
    pub major: Option<u32>,
    pub dvdvideo: bool,
    pub libx264: bool,
    pub libx265: bool,
    pub libsvtav1: bool,
    pub libopus: bool,
}

fn stdout_of(args: &[&str]) -> Option<String> {
    let mut out = String::new();
    discogre_process::run(
        Command::new("ffmpeg").args(args),
        &CancelToken::new(),
        |s, l| {
            if s == Stream::Stdout {
                out.push_str(l);
                out.push('\n');
            }
        },
    )
    .ok()?;
    Some(out)
}

/// `None` si ffmpeg est absent.
pub fn capabilities() -> Option<Capabilities> {
    let version_out = stdout_of(&["-hide_banner", "-version"])?;
    let demuxers = stdout_of(&["-hide_banner", "-demuxers"]).unwrap_or_default();
    let encoders = stdout_of(&["-hide_banner", "-encoders"]).unwrap_or_default();
    Some(parse(&version_out, &demuxers, &encoders))
}

pub fn parse(version_out: &str, demuxers: &str, encoders: &str) -> Capabilities {
    let version = version_out
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("ffmpeg version "))
        .and_then(|l| l.split_whitespace().next())
        .map(|v| v.trim_start_matches('n').to_string())
        .unwrap_or_default();
    let major = version
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|m| m.parse().ok());
    let has = |list: &str, name: &str| {
        list.lines()
            .any(|l| l.split_whitespace().nth(1) == Some(name))
    };
    Capabilities {
        major,
        dvdvideo: has(demuxers, "dvdvideo"),
        libx264: has(encoders, "libx264"),
        libx265: has(encoders, "libx265"),
        libsvtav1: has(encoders, "libsvtav1"),
        libopus: has(encoders, "libopus"),
        version,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_outputs() {
        let c = parse(
            "ffmpeg version n9.0.2 Copyright (c) 2000-2026\nbuilt with gcc",
            " D   dvdvideo        DVD-Video\n D   microdvd        MicroDVD",
            " V....D libx265              libx265 H.265 / HEVC (codec hevc)\n A....D libopus  libopus",
        );
        assert_eq!(c.version, "9.0.2");
        assert_eq!(c.major, Some(9));
        assert!(c.dvdvideo && c.libx265 && c.libopus);
        assert!(!c.libx264 && !c.libsvtav1);
    }

    #[test]
    fn git_build_version() {
        let c = parse("ffmpeg version N-118000-gabcdef Copyright", "", "");
        assert_eq!(c.version, "N-118000-gabcdef");
        assert_eq!(c.major, None);
    }
}
