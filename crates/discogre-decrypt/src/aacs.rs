use crate::DecryptError;

pub struct AacsDecryptor;

impl AacsDecryptor {
    pub fn open(_device: &std::path::Path) -> Result<Self, DecryptError> {
        Err(DecryptError::AacsFailed(
            "bindings libaacs non encore implémentés (prévu après la V1)".into(),
        ))
    }
}
