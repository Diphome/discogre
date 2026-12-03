use crate::DecryptError;

pub struct CssDecryptor;

impl CssDecryptor {
    pub fn open(_device: &std::path::Path) -> Result<Self, DecryptError> {
        Err(DecryptError::CssFailed(
            "bindings libdvdcss non encore implémentés — le déchiffrement CSS est assuré par libdvdread/libdvdnav".into(),
        ))
    }
}
