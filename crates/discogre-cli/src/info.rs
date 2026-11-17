//! `discogre info`.

use discogre_config::Config;
use discogre_detect::DiscInfo;
use std::path::Path;

pub fn run(device: &Path, _config: &Config, json: bool) -> anyhow::Result<()> {
    let info = DiscInfo::detect(device)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&info)?);
        return Ok(());
    }
    println!("Source  : {}", info.device_path.display());
    println!("Type    : {}", info.disc_type);
    if let Some(l) = &info.label {
        println!("Label   : {l}");
    }
    if info.size_bytes > 0 {
        println!("Taille  : {:.2} Go", info.size_bytes as f64 / 1e9);
    }
    Ok(())
}
