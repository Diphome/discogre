//! Vérification des rips : AccurateRip et sommes de contrôle.

pub mod accuraterip;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct VerifyResult {
    pub track: u32,
    pub status: VerifyStatus,
    pub ar_confidence: Option<u32>,
    pub crc_v1: u32,
    pub crc_v2: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum VerifyStatus {
    AccurateRipMatch,
    AccurateRipMatchV2,
    AccurateRipMismatch,
    NotInDatabase,
}

impl std::fmt::Display for VerifyStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::AccurateRipMatch => "exact (AccurateRip v1)",
            Self::AccurateRipMatchV2 => "exact (AccurateRip v2)",
            Self::AccurateRipMismatch => "DIFFÉRENT de la base AccurateRip",
            Self::NotInDatabase => "absent de la base AccurateRip",
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum VerifyError {
    #[error("AccurateRip : erreur réseau : {0}")]
    Network(String),
    #[error("AccurateRip : réponse invalide : {0}")]
    Parse(String),
}

/// CRC32 (somme de contrôle classique des journaux de rip).
pub fn crc32(frames: &[u32]) -> u32 {
    let mut h = crc32fast::Hasher::new();
    for f in frames {
        h.update(&f.to_le_bytes());
    }
    h.finalize()
}
