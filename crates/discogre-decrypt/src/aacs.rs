use crate::DecryptError;

pub struct AacsDecryptor {
    // TODO: libaacs handle via FFI
}

impl AacsDecryptor {
    pub fn open(_device: &std::path::Path) -> Result<Self, DecryptError> {
        todo!("Phase 3 : bindings libaacs")
    }
}
