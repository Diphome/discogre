//! Détection + analyse du disque, aiguillage par type.

use crate::CoreError;
use crate::dvd::{DvdAnalysis, analyze_dvd};
use discogre_detect::{DiscInfo, DiscType};
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Analysis {
    Dvd(Box<DvdAnalysis>),
}

pub fn analyze(device: &Path) -> Result<Analysis, CoreError> {
    let info = DiscInfo::detect(device)?;
    match info.disc_type {
        DiscType::DvdVideo | DiscType::DataDisc | DiscType::Unknown => {
            Ok(Analysis::Dvd(Box::new(analyze_dvd(info)?)))
        }
        DiscType::BluRay | DiscType::UhdBluRay => Err(CoreError::UnsupportedDisc(
            "Blu-ray : prévu après la V1".into(),
        )),
        DiscType::CdAudio | DiscType::CdMixed => Err(CoreError::UnsupportedDisc(
            "CD audio : arrive en v0.3".into(),
        )),
    }
}
