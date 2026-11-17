//! Correspondance entre codes de langue ISO 639-1 (config, IFO) et 639-2 (ffmpeg).

const TABLE: &[(&str, &[&str])] = &[
    ("fr", &["fre", "fra"]),
    ("en", &["eng"]),
    ("de", &["ger", "deu"]),
    ("es", &["spa"]),
    ("it", &["ita"]),
    ("nl", &["dut", "nld"]),
    ("pt", &["por"]),
    ("ja", &["jpn"]),
    ("zh", &["chi", "zho"]),
    ("ru", &["rus"]),
    ("pl", &["pol"]),
    ("sv", &["swe"]),
    ("da", &["dan"]),
    ("no", &["nor"]),
    ("fi", &["fin"]),
    ("cs", &["cze", "ces"]),
    ("hu", &["hun"]),
    ("el", &["gre", "ell"]),
    ("tr", &["tur"]),
    ("ko", &["kor"]),
    ("ar", &["ara"]),
    ("he", &["heb"]),
];

/// `true` si `code` (2 ou 3 lettres) désigne la langue préférée `pref`.
pub fn matches(pref: &str, code: &str) -> bool {
    let pref = pref.trim().to_ascii_lowercase();
    let code = code.trim().to_ascii_lowercase();
    if pref.is_empty() || code.is_empty() {
        return false;
    }
    if pref == code {
        return true;
    }
    TABLE.iter().any(|(two, threes)| {
        let group = |c: &str| c == *two || threes.contains(&c);
        group(&pref) && group(&code)
    })
}

/// Rang de `code` dans les langues préférées (0 = meilleure), `None` si absent.
pub fn rank(preferred: &[String], code: Option<&str>) -> Option<usize> {
    let code = code?;
    preferred.iter().position(|p| matches(p, code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching() {
        assert!(matches("fr", "fre"));
        assert!(matches("fr", "fra"));
        assert!(matches("FR", "fr"));
        assert!(matches("fre", "fra"));
        assert!(!matches("fr", "eng"));
        assert!(!matches("fr", ""));
        let pref = vec!["fr".to_string(), "en".to_string()];
        assert_eq!(rank(&pref, Some("eng")), Some(1));
        assert_eq!(rank(&pref, Some("jpn")), None);
        assert_eq!(rank(&pref, None), None);
    }
}
