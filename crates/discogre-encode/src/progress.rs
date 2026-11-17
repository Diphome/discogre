//! Parsing de la sortie `ffmpeg -progress pipe:1` (blocs `clé=valeur`
//! terminés par `progress=continue|end`).

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EncodeProgress {
    /// Position dans la sortie, en secondes.
    pub out_time_secs: f64,
    pub frame: u64,
    pub fps: f64,
    /// Vitesse relative au temps réel (1.0 = temps réel).
    pub speed: f64,
    pub total_size: u64,
    /// `progress=end` reçu.
    pub done: bool,
}

#[derive(Debug, Default)]
pub struct ProgressParser {
    cur: EncodeProgress,
}

impl ProgressParser {
    /// Ajoute une ligne ; retourne un instantané à chaque fin de bloc.
    pub fn feed(&mut self, line: &str) -> Option<EncodeProgress> {
        let (k, v) = line.split_once('=')?;
        let v = v.trim();
        match k.trim() {
            "frame" => self.cur.frame = v.parse().unwrap_or(self.cur.frame),
            "fps" => self.cur.fps = v.parse().unwrap_or(self.cur.fps),
            "total_size" => self.cur.total_size = v.parse().unwrap_or(self.cur.total_size),
            // out_time_ms est en microsecondes (historique ffmpeg), comme out_time_us.
            "out_time_us" | "out_time_ms" => {
                if let Ok(us) = v.parse::<i64>() {
                    self.cur.out_time_secs = us.max(0) as f64 / 1e6;
                }
            }
            "out_time" => {
                if let Some(s) = parse_hms(v) {
                    self.cur.out_time_secs = s;
                }
            }
            "speed" => {
                if let Ok(s) = v.trim_end_matches('x').trim().parse() {
                    self.cur.speed = s;
                }
            }
            "progress" => {
                self.cur.done = v == "end";
                return Some(self.cur.clone());
            }
            _ => {}
        }
        None
    }
}

/// `HH:MM:SS.micro` → secondes.
pub fn parse_hms(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.starts_with('-') {
        return None;
    }
    let mut parts = s.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(h * 3600.0 + m * 60.0 + sec)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "frame=120\nfps=48.00\nstream_0_0_q=28.0\nbitrate=N/A\ntotal_size=1048576\nout_time_us=5000000\nout_time_ms=5000000\nout_time=00:00:05.000000\ndup_frames=0\ndrop_frames=0\nspeed=1.92x\nprogress=continue\nframe=240\nfps=N/A\ntotal_size=2097152\nout_time_us=N/A\nout_time=00:00:10.000000\nspeed=N/A\nprogress=end\n";

    #[test]
    fn parses_blocks() {
        let mut p = ProgressParser::default();
        let snaps: Vec<_> = SAMPLE.lines().filter_map(|l| p.feed(l)).collect();
        assert_eq!(snaps.len(), 2);
        assert_eq!(snaps[0].frame, 120);
        assert_eq!(snaps[0].out_time_secs, 5.0);
        assert_eq!(snaps[0].speed, 1.92);
        assert!(!snaps[0].done);
        // N/A conserve la dernière valeur connue ; out_time sert de repli.
        assert_eq!(snaps[1].fps, 48.0);
        assert_eq!(snaps[1].out_time_secs, 10.0);
        assert_eq!(snaps[1].total_size, 2097152);
        assert!(snaps[1].done);
    }

    #[test]
    fn hms() {
        assert_eq!(parse_hms("01:02:03.5"), Some(3723.5));
        assert_eq!(parse_hms("N/A"), None);
        assert_eq!(parse_hms("-00:00:00.1"), None);
    }
}
