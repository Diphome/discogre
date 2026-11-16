mod device;
mod identify;

pub use device::OpticalDrive;
pub use identify::DiscType;

#[derive(Debug, Clone)]
pub struct DiscInfo {
    pub disc_type: DiscType,
    pub label: Option<String>,
    pub size_bytes: u64,
    pub device_path: std::path::PathBuf,
}
