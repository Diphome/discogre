use crate::DecryptError;

pub struct CssDecryptor {
    // TODO: dvdcss handle via FFI
}

impl CssDecryptor {
    pub fn open(_device: &std::path::Path) -> Result<Self, DecryptError> {
        todo!("Phase 2 : bindings libdvdcss")
    }
}
