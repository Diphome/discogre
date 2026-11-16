//! Vérification de l'espace disque disponible.

use crate::CoreError;
use std::path::Path;

/// Octets disponibles pour l'utilisateur sur le système de fichiers de `path`
/// (ou de son premier ancêtre existant).
pub fn available_bytes(path: &Path) -> std::io::Result<u64> {
    let mut p = path;
    while !p.exists() {
        p = p.parent().unwrap_or(Path::new("/"));
    }
    let st = nix::sys::statvfs::statvfs(p).map_err(std::io::Error::from)?;
    Ok(st.blocks_available() as u64 * st.fragment_size() as u64)
}

pub fn ensure_space(path: &Path, needed: u64) -> Result<(), CoreError> {
    let available = available_bytes(path)?;
    if available < needed {
        return Err(CoreError::InsufficientSpace {
            path: path.to_path_buf(),
            needed,
            available,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_space_on_missing_subdir() {
        let p = std::env::temp_dir().join("discogre-inexistant/a/b");
        assert!(available_bytes(&p).unwrap() > 0);
        assert!(ensure_space(&p, 1).is_ok());
        assert!(matches!(
            ensure_space(&p, u64::MAX),
            Err(CoreError::InsufficientSpace { .. })
        ));
    }
}
