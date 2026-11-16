#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscType {
    CdAudio,
    CdMixed,
    DvdVideo,
    BluRay,
    UhdBluRay,
    DataDisc,
    Unknown,
}

impl std::fmt::Display for DiscType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CdAudio => write!(f, "CD Audio"),
            Self::CdMixed => write!(f, "CD Mixte"),
            Self::DvdVideo => write!(f, "DVD Vidéo"),
            Self::BluRay => write!(f, "Blu-ray"),
            Self::UhdBluRay => write!(f, "UHD Blu-ray"),
            Self::DataDisc => write!(f, "Disque de données"),
            Self::Unknown => write!(f, "Inconnu"),
        }
    }
}
