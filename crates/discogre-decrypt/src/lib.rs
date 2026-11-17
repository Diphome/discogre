#[cfg(feature = "bluray")]
pub mod aacs;
#[cfg(feature = "dvd")]
pub mod css;

#[derive(Debug, thiserror::Error)]
pub enum DecryptError {
    #[error("libdvdcss non trouvée — installez libdvdcss via votre gestionnaire de paquets")]
    DvdcssNotFound,
    #[error("échec du décryptage CSS : {0}")]
    CssFailed(String),
    #[error("clé AACS non trouvée — vérifiez votre fichier KEYDB.cfg dans ~/.config/aacs/")]
    AacsKeyNotFound,
    #[error("échec du décryptage AACS : {0}")]
    AacsFailed(String),
    #[error("échec du décryptage BD+ : {0}")]
    BdplusFailed(String),
}
