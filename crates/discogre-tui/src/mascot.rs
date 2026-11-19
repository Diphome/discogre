//! La mascotte : un ogre en pixel art qui réagit à ce qui se passe.
//!
//! Les animations sont des bandes PNG de `assets/mascotte/animations/`
//! (images de 48×48 côte à côte), décodées une fois au premier affichage.
//! L'ogre a une animation de fond, déduite de l'état de l'application, et
//! des réactions ponctuelles (avertissement, fin de rip…) qui passent devant
//! pendant quelques secondes.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Côté d'une image d'animation, en pixels.
const CELL: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Anim {
    Idle,
    Affame,
    Dormir,
    Ramasser,
    Examiner,
    Marche,
    Chercher,
    Heureux,
    Manger,
    Course,
    Encoder,
    Verifier,
    Porter,
    Victoire,
    Ejecter,
    Surpris,
    Erreur,
    Colere,
    Triste,
}

macro_rules! strip {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../assets/mascotte/animations/",
            $name,
            ".png"
        ))
    };
}

impl Anim {
    pub const ALL: [Anim; 19] = [
        Anim::Idle,
        Anim::Affame,
        Anim::Dormir,
        Anim::Ramasser,
        Anim::Examiner,
        Anim::Marche,
        Anim::Chercher,
        Anim::Heureux,
        Anim::Manger,
        Anim::Course,
        Anim::Encoder,
        Anim::Verifier,
        Anim::Porter,
        Anim::Victoire,
        Anim::Ejecter,
        Anim::Surpris,
        Anim::Erreur,
        Anim::Colere,
        Anim::Triste,
    ];

    /// Bande PNG, images par seconde, boucle.
    fn spec(self) -> (&'static [u8], u32, bool) {
        match self {
            Anim::Idle => (strip!("idle"), 5, true),
            Anim::Affame => (strip!("affame"), 6, true),
            Anim::Dormir => (strip!("dormir"), 4, true),
            Anim::Ramasser => (strip!("ramasser"), 4, true),
            Anim::Examiner => (strip!("examiner"), 6, true),
            Anim::Marche => (strip!("marche"), 8, true),
            Anim::Chercher => (strip!("chercher"), 5, true),
            Anim::Heureux => (strip!("heureux"), 6, true),
            Anim::Manger => (strip!("manger"), 8, true),
            Anim::Course => (strip!("course"), 12, true),
            Anim::Encoder => (strip!("encoder"), 6, true),
            Anim::Verifier => (strip!("verifier"), 3, true),
            Anim::Porter => (strip!("porter"), 6, true),
            Anim::Victoire => (strip!("victoire"), 10, true),
            Anim::Ejecter => (strip!("ejecter"), 10, false),
            Anim::Surpris => (strip!("surpris"), 8, false),
            Anim::Erreur => (strip!("erreur"), 8, true),
            Anim::Colere => (strip!("colere"), 10, true),
            Anim::Triste => (strip!("triste"), 2, true),
        }
    }

    /// Répliques, tirées à tour de rôle.
    fn lines(self) -> &'static [&'static str] {
        match self {
            Anim::Idle => &["…", "J'ai un petit creux.", "Rien à croquer ?"],
            Anim::Affame => &[
                "Un disque ! Entrée pour le croquer.",
                "Ça sent le polycarbonate…",
                "Miam, un disque tout frais !",
            ],
            Anim::Dormir => &["Zzz…", "Rrrr… pschhh…", "Zzz… miam… zzz…"],
            Anim::Ramasser => &["Tiroir ouvert : glisse-moi un disque."],
            Anim::Examiner => &["Voyons voir ce disque…", "Hmm, appétissant."],
            Anim::Marche => &["J'arrive, j'arrive…", "Je lis le menu."],
            Anim::Chercher => &["C'est quoi le nom, déjà ?", "Je fouille les fiches…"],
            Anim::Heureux => &["Trouvé !", "Je connais celui-là !", "Délicieux !"],
            Anim::Manger => &[
                "Croc… croc…",
                "Miam, des secteurs !",
                "Ça a un goût de MPEG-2.",
                "On ne parle pas la bouche pleine.",
                "Mmmh, croustillant.",
                "Encore une piste…",
                "Je mâche bien, promis.",
                "Ça se mange sans faim.",
            ],
            Anim::Course => &["Dernière bouchée !", "Le sprint final !"],
            Anim::Encoder => &[
                "Je digère…",
                "Ça mijote.",
                "Laisse-moi digérer.",
                "Gargouillis…",
                "Je compresse, je compresse.",
                "Ça chauffe là-dedans.",
            ],
            Anim::Verifier => &["Tout est en ordre ?", "Je vérifie la recette."],
            Anim::Porter => &["Je range ça."],
            Anim::Victoire => &["Burp. Fichier livré !", "Délicieux !", "Encore !"],
            Anim::Ejecter => &["Suivant !", "Au suivant !"],
            Anim::Surpris => &["Oh ?", "Hein ?!"],
            Anim::Erreur => &["Aïe… indigeste.", "Il m'est resté en travers."],
            Anim::Colere => &["Grrr !", "Rends-moi mon disque !"],
            Anim::Triste => &["Bon… tant pis.", "Pas de repas aujourd'hui."],
        }
    }
}

/// Intermèdes possibles pendant une longue animation de fond, avec leurs
/// répliques propres.
fn interludes(base: Anim) -> &'static [(Anim, &'static [&'static str])] {
    match base {
        Anim::Manger => &[
            (
                Anim::Examiner,
                &["Tiens, une rayure ?", "Voyons la suite du menu…"],
            ),
            (
                Anim::Heureux,
                &["Un régal !", "Meilleur disque de la semaine."],
            ),
            (
                Anim::Chercher,
                &["Où j'en étais ?", "Il en reste beaucoup ?"],
            ),
        ],
        Anim::Encoder => &[
            (
                Anim::Dormir,
                &["Petite sieste digestive…", "Zzz… ça mijote…"],
            ),
            (Anim::Verifier, &["Je surveille la cuisson."]),
            (Anim::Idle, &["Patience…", "Ça prend le temps qu'il faut."]),
        ],
        Anim::Verifier => &[(Anim::Examiner, &["Hmm, tout a l'air bon."])],
        Anim::Chercher => &[(Anim::Examiner, &["Ça me dit quelque chose…"])],
        Anim::Affame => &[
            (Anim::Marche, &["Je tourne autour du disque…"]),
            (Anim::Examiner, &["Il a l'air bon, celui-là."]),
        ],
        Anim::Idle => &[
            (Anim::Marche, &["Je me dégourdis les jambes."]),
            (Anim::Chercher, &["Pas un disque qui traîne ?"]),
        ],
        _ => &[],
    }
}

/// Changement de réplique pendant une même animation.
const LINE_EVERY: Duration = Duration::from_secs(9);
/// Écart entre deux intermèdes (bornes, en secondes).
const INTERLUDE_GAP: (u64, u64) = (14, 35);

/// Pixel RGB, `None` = transparent.
type Px = Option<[u8; 3]>;

/// Image recadrée sur la zone utile commune à toutes les animations.
struct Image {
    w: usize,
    h: usize,
    px: Vec<Px>,
}

impl Image {
    fn get(&self, x: usize, y: usize) -> Px {
        if x < self.w && y < self.h {
            self.px[y * self.w + x]
        } else {
            None
        }
    }

    /// Réduction par 2 : couleur majoritaire de chaque bloc 2×2, transparent
    /// si le bloc l'est en majorité.
    fn half(&self) -> Image {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let block: Vec<[u8; 3]> = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .filter_map(|(dx, dy)| self.get(2 * x + dx, 2 * y + dy))
                    .collect();
                px.push(if block.len() < 2 {
                    None
                } else {
                    block
                        .iter()
                        .max_by_key(|c| block.iter().filter(|o| o == c).count())
                        .copied()
                });
            }
        }
        Image { w, h, px }
    }
}

struct Sheet {
    full: Vec<Image>,
    half: Vec<Image>,
}

struct Sprites {
    sheets: Vec<Sheet>,
    /// Taille d'une image recadrée.
    w: usize,
    h: usize,
}

fn decode(png_bytes: &[u8]) -> (usize, usize, Vec<Px>) {
    let mut dec = png::Decoder::new(std::io::Cursor::new(png_bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().expect("PNG de la mascotte invalide");
    let mut buf = vec![0; r.output_buffer_size().expect("PNG trop grand")];
    let info = r.next_frame(&mut buf).expect("PNG de la mascotte invalide");
    let ch = info.color_type.samples();
    let px = buf[..info.buffer_size()]
        .chunks_exact(ch)
        .map(|p| match ch {
            4 if p[3] < 128 => None,
            3 | 4 => Some([p[0], p[1], p[2]]),
            _ => Some([p[0], p[0], p[0]]),
        })
        .collect();
    (info.width as usize, info.height as usize, px)
}

fn sprites() -> &'static Sprites {
    static S: OnceLock<Sprites> = OnceLock::new();
    S.get_or_init(|| {
        let strips: Vec<(usize, Vec<Px>)> = Anim::ALL
            .iter()
            .map(|a| {
                let (w, h, px) = decode(a.spec().0);
                assert_eq!(h, CELL, "{a:?} : hauteur de bande");
                assert_eq!(w % CELL, 0, "{a:?} : largeur de bande");
                (w, px)
            })
            .collect();
        // Zone utile commune : les animations restent ancrées au même endroit.
        let (mut x0, mut y0, mut x1, mut y1) = (CELL, CELL, 0, 0);
        for (w, px) in &strips {
            for (i, p) in px.iter().enumerate() {
                if p.is_some() {
                    let (x, y) = ((i % w) % CELL, i / w);
                    x0 = x0.min(x);
                    x1 = x1.max(x + 1);
                    y0 = y0.min(y);
                    y1 = y1.max(y + 1);
                }
            }
        }
        let (cw, chh) = (x1 - x0, y1 - y0);
        let sheets = strips
            .iter()
            .map(|(w, px)| {
                let full: Vec<Image> = (0..w / CELL)
                    .map(|f| Image {
                        w: cw,
                        h: chh,
                        px: (y0..y1)
                            .flat_map(|y| (x0..x1).map(move |x| (y, f * CELL + x)))
                            .map(|(y, x)| px[y * w + x])
                            .collect(),
                    })
                    .collect();
                let half = full.iter().map(Image::half).collect();
                Sheet { full, half }
            })
            .collect();
        Sprites {
            sheets,
            w: cw,
            h: chh,
        }
    })
}

/// Taille d'affichage, en cellules du terminal (deux pixels par cellule en hauteur).
pub fn size(half: bool) -> (u16, u16) {
    let s = sprites();
    let (w, h) = if half {
        (s.w.div_ceil(2), s.h.div_ceil(2))
    } else {
        (s.w, s.h)
    };
    (w as u16, h.div_ceil(2) as u16)
}

/// Dessine une image avec des demi-blocs : `▀` porte le pixel du haut en
/// avant-plan et celui du bas en arrière-plan. Les pixels transparents
/// laissent le fond du terminal intact. Renvoie la ligne du terminal où
/// commence le dessin (le haut de la tête), pour y accrocher la bulle.
pub fn render(anim: Anim, frame: usize, half: bool, area: Rect, buf: &mut Buffer) -> u16 {
    let sheet = &sprites().sheets[Anim::ALL.iter().position(|a| *a == anim).unwrap_or(0)];
    let frames = if half { &sheet.half } else { &sheet.full };
    let img = &frames[frame % frames.len()];
    let rgb = |c: [u8; 3]| Color::Rgb(c[0], c[1], c[2]);
    let top = img
        .px
        .iter()
        .position(Option::is_some)
        .map_or(0, |i| i / img.w / 2);
    for cy in 0..area.height.min(img.h.div_ceil(2) as u16) {
        for cx in 0..area.width.min(img.w as u16) {
            let (x, y) = (cx as usize, 2 * cy as usize);
            let cell = &mut buf[(area.x + cx, area.y + cy)];
            match (img.get(x, y), img.get(x, y + 1)) {
                (None, None) => continue,
                (Some(t), None) => {
                    cell.set_symbol("▀").set_fg(rgb(t)).set_bg(Color::Reset);
                }
                (None, Some(b)) => {
                    cell.set_symbol("▄").set_fg(rgb(b)).set_bg(Color::Reset);
                }
                (Some(t), Some(b)) => {
                    cell.set_symbol("▀").set_fg(rgb(t)).set_bg(rgb(b));
                }
            }
        }
    }
    area.y + top as u16
}

/// Une animation jouée depuis `since`.
#[derive(Debug, Clone, Copy)]
struct Playing {
    anim: Anim,
    since: Instant,
    /// Numéro de passage, pour varier les répliques.
    turn: usize,
    lines: &'static [&'static str],
}

/// État de la mascotte : animation de fond et réaction en cours.
#[derive(Debug)]
pub struct Mascot {
    base: Playing,
    reaction: Option<(Playing, Duration)>,
    turns: usize,
    /// Prochain intermède possible.
    next_interlude: Instant,
    rng: u64,
}

impl Mascot {
    pub fn new(now: Instant) -> Self {
        Self {
            base: Playing {
                anim: Anim::Idle,
                since: now,
                turn: 0,
                lines: Anim::Idle.lines(),
            },
            reaction: None,
            turns: 0,
            next_interlude: now,
            rng: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0x9e37_79b9, |d| d.as_nanos() as u64)
                | 1,
        }
        .with_gap(now)
    }

    /// Pseudo-aléa xorshift : juste de quoi éviter un rythme mécanique.
    fn rand(&mut self, n: u64) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng % n.max(1)
    }

    fn with_gap(mut self, now: Instant) -> Self {
        self.schedule(now);
        self
    }

    fn schedule(&mut self, now: Instant) {
        let (lo, hi) = INTERLUDE_GAP;
        self.next_interlude = now + Duration::from_secs(lo + self.rand(hi - lo + 1));
    }

    fn play(&mut self, anim: Anim, lines: &'static [&'static str], now: Instant) -> Playing {
        self.turns += 1;
        let start = self.rand(lines.len() as u64) as usize;
        Playing {
            anim,
            since: now,
            turn: self.turns + start,
            lines,
        }
    }

    /// Animation de fond ; redémarre seulement si elle change. Pendant une
    /// longue animation, glisse de temps en temps un court intermède.
    pub fn set_base(&mut self, anim: Anim, now: Instant) {
        if self.base.anim != anim {
            self.base = self.play(anim, anim.lines(), now);
            self.schedule(now);
            return;
        }
        let busy = self
            .reaction
            .is_some_and(|(p, d)| now.saturating_duration_since(p.since) < d);
        if busy || now < self.next_interlude {
            return;
        }
        let pool = interludes(anim);
        if !pool.is_empty() {
            let (a, lines) = pool[self.rand(pool.len() as u64) as usize];
            let (_, fps, _) = a.spec();
            // Deux à trois tours de l'animation, au moins 2,5 s.
            let laps = 2 + self.rand(2) as u32;
            let dur = Duration::from_millis(
                (frame_count(a) as u64 * 1000 * u64::from(laps) / u64::from(fps)).max(2500),
            );
            let p = self.play(a, lines, now);
            self.reaction = Some((p, dur));
        }
        self.schedule(now);
    }

    /// Réaction jouée par-dessus le fond pendant `dur`.
    pub fn react(&mut self, anim: Anim, dur: Duration, now: Instant) {
        let p = self.play(anim, anim.lines(), now);
        self.reaction = Some((p, dur));
        self.schedule(now);
    }

    fn current(&self, now: Instant) -> Playing {
        match self.reaction {
            Some((p, dur)) if now.saturating_duration_since(p.since) < dur => p,
            _ => self.base,
        }
    }

    /// Animation, image à afficher et réplique.
    pub fn frame(&self, now: Instant) -> (Anim, usize, &'static str) {
        let p = self.current(now);
        let (_, fps, looping) = p.anim.spec();
        let n = frame_count(p.anim);
        let i = (now.saturating_duration_since(p.since).as_millis() * fps as u128 / 1000) as usize;
        let i = if looping { i % n } else { i.min(n - 1) };
        let lap =
            (now.saturating_duration_since(p.since).as_secs() / LINE_EVERY.as_secs()) as usize;
        (p.anim, i, p.lines[(p.turn + lap) % p.lines.len()])
    }
}

fn frame_count(anim: Anim) -> usize {
    let i = Anim::ALL.iter().position(|a| *a == anim).unwrap_or(0);
    sprites().sheets[i].full.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_strip_decodes_and_matches_the_manifest() {
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../../../assets/mascotte/animations.json")).unwrap();
        let names = [
            "idle", "affame", "dormir", "ramasser", "examiner", "marche", "chercher", "heureux",
            "manger", "course", "encoder", "verifier", "porter", "victoire", "ejecter", "surpris",
            "erreur", "colere", "triste",
        ];
        assert_eq!(manifest.as_object().unwrap().len(), Anim::ALL.len());
        for (a, name) in Anim::ALL.iter().zip(names) {
            let m = &manifest[name];
            let (_, fps, looping) = a.spec();
            assert_eq!(m["fps"], fps, "{name}");
            assert_eq!(m["boucle"], looping, "{name}");
            assert_eq!(m["images"], frame_count(*a), "{name}");
        }
        let (w, h) = size(false);
        assert!(w <= 48 && h <= 24 && w > 20, "{w}×{h}");
        let (hw, hh) = size(true);
        assert!(hw <= w.div_ceil(2) && hh <= h.div_ceil(2) + 1);
    }

    #[test]
    fn reaction_overrides_base_then_expires() {
        let t0 = Instant::now();
        let mut m = Mascot::new(t0);
        m.set_base(Anim::Manger, t0);
        m.react(Anim::Surpris, Duration::from_secs(2), t0);
        assert_eq!(m.frame(t0 + Duration::from_secs(1)).0, Anim::Surpris);
        // Animation sans boucle : reste sur sa dernière image.
        assert_eq!(
            m.frame(t0 + Duration::from_millis(1900)).1,
            frame_count(Anim::Surpris) - 1
        );
        assert_eq!(m.frame(t0 + Duration::from_secs(3)).0, Anim::Manger);
    }

    #[test]
    fn base_restarts_only_when_it_changes() {
        let t0 = Instant::now();
        let mut m = Mascot::new(t0);
        m.set_base(Anim::Manger, t0);
        m.set_base(Anim::Manger, t0 + Duration::from_millis(250));
        // 8 i/s : 250 ms après le début → image 2.
        assert_eq!(m.frame(t0 + Duration::from_millis(250)).1, 2);
        m.set_base(Anim::Encoder, t0 + Duration::from_millis(250));
        assert_eq!(m.frame(t0 + Duration::from_millis(250)).1, 0);
    }

    #[test]
    fn long_base_gets_interludes_and_rotating_lines() {
        let t0 = Instant::now();
        let mut m = Mascot::new(t0);
        m.set_base(Anim::Manger, t0);
        let first = m.frame(t0).2;
        let mut anims = std::collections::HashSet::new();
        let mut lines = std::collections::HashSet::new();
        for s in 0..300 {
            let t = t0 + Duration::from_secs(s);
            m.set_base(Anim::Manger, t);
            let (a, _, l) = m.frame(t);
            anims.insert(a);
            lines.insert(l);
        }
        assert!(
            anims.contains(&Anim::Manger) && anims.len() > 1,
            "{anims:?}"
        );
        assert!(lines.len() > 3 && lines.contains(first), "{lines:?}");
    }

    #[test]
    fn render_uses_half_blocks_and_keeps_transparency() {
        let (w, h) = size(true);
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        render(Anim::Idle, 0, true, area, &mut buf);
        let symbols: Vec<&str> = buf.content().iter().map(|c| c.symbol()).collect();
        assert!(symbols.contains(&"▀"));
        assert!(symbols.contains(&" "), "les coins restent transparents");
    }
}
