//! Nettoyage des labels de volume DVD (`THE_MOVIE_DISC_1` → `The Movie`).

/// Jetons parasites retirés en fin de label.
fn is_noise(tok: &str) -> bool {
    const WORDS: &[&str] = &[
        "PAL",
        "NTSC",
        "WS",
        "FS",
        "WIDESCREEN",
        "FULLSCREEN",
        "SE",
        "CE",
        "UK",
        "US",
        "EU",
        "FR",
        "FRA",
        "FRE",
        "EN",
        "ENG",
        "16X9",
        "4X3",
        "DVD",
        "DVD5",
        "DVD9",
        "DVDVIDEO",
        "VIDEO",
        "DISC",
        "DISK",
        "SIDEA",
        "SIDEB",
        "RETAIL",
        // Codes pays/région (ISO 3166 alpha-3) fréquents sur les éditions européennes.
        "GBR",
        "GER",
        "DEU",
        "FRA",
        "ESP",
        "ITA",
        "NLD",
        "BEL",
        "SWE",
        "NOR",
        "DNK",
        "FIN",
        "USA",
        "CAN",
        "AUS",
        "NOR",
        "DES",
        "NORDIC",
        "SCAN",
        "BENELUX",
    ];
    if WORDS.contains(&tok) {
        return true;
    }
    let prefixed = |p: &str| {
        tok.strip_prefix(p)
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
    };
    ["DISC", "DISK", "CD", "D", "R", "Z", "ZONE", "REGION"]
        .iter()
        .any(|p| prefixed(p))
}

const NUMBERED: &[&str] = &["DISC", "DISK", "CD", "DVD", "PART", "VOL", "SIDE"];

/// Labels génériques sans information.
const GENERIC: &[&str] = &[
    "DVD",
    "DVDVIDEO",
    "DVD VIDEO",
    "VIDEO TS",
    "DVDVOLUME",
    "VOLUME",
    "NO NAME",
];

/// Retourne un titre lisible, ou `None` si le label n'apporte rien.
pub fn clean_volume_label(label: &str) -> Option<String> {
    let normalized: String = label
        .chars()
        .map(|c| {
            if c == '_' || c == '.' || c == '-' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let upper = normalized.to_uppercase();
    if GENERIC.contains(&upper.trim()) {
        return None;
    }
    let mut toks: Vec<&str> = upper.split_whitespace().collect();
    loop {
        let n = toks.len();
        if n == 0 {
            break;
        }
        let last = toks[n - 1];
        if n >= 2 && last.chars().all(|c| c.is_ascii_digit()) && NUMBERED.contains(&toks[n - 2]) {
            toks.truncate(n - 2);
        } else if n >= 2 && is_noise(last) {
            toks.pop();
        } else {
            break;
        }
    }
    if toks.is_empty() || (toks.len() == 1 && is_noise(toks[0])) {
        return None;
    }
    Some(
        toks.iter()
            .map(|t| {
                let lower = t.to_lowercase();
                let mut c = lower.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().chain(c).collect(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_world_labels() {
        let cases = [
            ("ALIEN", Some("Alien")),
            ("THE_MATRIX", Some("The Matrix")),
            ("THE_MOVIE_DISC_1", Some("The Movie")),
            ("INCEPTION_DISC1", Some("Inception")),
            ("LOTR_FOTR_D1", Some("Lotr Fotr")),
            ("SHREK2_PAL", Some("Shrek2")),
            ("STAR_WARS_EP4_WS", Some("Star Wars Ep4")),
            ("LE_DINER_DE_CONS", Some("Le Diner De Cons")),
            ("HARRY_POTTER_1_FS", Some("Harry Potter 1")),
            ("GLADIATOR_SE_D2", Some("Gladiator")),
            ("PULP_FICTION_R2_FR", Some("Pulp Fiction")),
            ("TITANIC_DVD9", Some("Titanic")),
            ("BOURNE_IDENTITY_16X9", Some("Bourne Identity")),
            ("AMÉLIE_POULAIN", Some("Amélie Poulain")),
            ("SERIE_S01_DISC_2", Some("Serie S01")),
            (
                "Pirates_Of_The_Carribean_4_GBR_DES",
                Some("Pirates Of The Carribean 4"),
            ),
            ("DVD_VIDEO", None),
            ("DVD", None),
            ("", None),
            ("  ", None),
        ];
        for (input, expected) in cases {
            assert_eq!(
                clean_volume_label(input).as_deref(),
                expected,
                "label {input:?}"
            );
        }
    }
}
