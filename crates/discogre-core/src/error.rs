#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("aucun disque détecté")]
    NoDisc,
    #[error("type de disque non supporté")]
    UnsupportedDisc,
    #[error("échec du décryptage : {0}")]
    Decryption(String),
    #[error("échec de l'extraction : {0}")]
    Extraction(String),
    #[error("échec de l'encodage : {0}")]
    Encoding(String),
    #[error("espace disque insuffisant : {needed} octets requis, {available} disponibles")]
    InsufficientSpace { needed: u64, available: u64 },
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
