//! Détection + analyse du disque, aiguillage par type.

use crate::CoreError;
use crate::cd::{CdAnalysis, analyze_cd};
use crate::dvd::{DvdAnalysis, analyze_dvd};
use discogre_config::Config;
use discogre_detect::{DiscInfo, DiscType};
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Analysis {
    Dvd(Box<DvdAnalysis>),
    Cd(Box<CdAnalysis>),
}

pub fn analyze(device: &Path, config: &Config) -> Result<Analysis, CoreError> {
    let info = DiscInfo::detect(device)?;
    match info.disc_type {
        DiscType::CdAudio | DiscType::CdMixed => {
            Ok(Analysis::Cd(Box::new(analyze_cd(info, config)?)))
        }
        DiscType::DvdVideo | DiscType::DataDisc | DiscType::Unknown => {
            Ok(Analysis::Dvd(Box::new(analyze_dvd(info)?)))
        }
        DiscType::BluRay | DiscType::UhdBluRay => Err(CoreError::UnsupportedDisc(
            "Blu-ray : prévu après la V1".into(),
        )),
    }
}
