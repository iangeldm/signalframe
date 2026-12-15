//! Operaciones con archivos que `std` no ofrece.

use std::io;
use std::path::Path;

/// Intercambia lo que hay en `a` y en `b` (archivos o carpetas del mismo
/// volumen). Windows no tiene un intercambio atómico: se renombra `a` a un
/// nombre temporal, `b` a `a` y el temporal a `b`, y si algo falla se deshace.
pub fn swap(a: &Path, b: &Path) -> io::Result<()> {
    let tmp = a.with_extension(format!("swap-{}", std::process::id()));
    std::fs::rename(a, &tmp)?;
    if let Err(error) = std::fs::rename(b, a) {
        let _ = std::fs::rename(&tmp, a);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&tmp, b) {
        let _ = std::fs::rename(a, b);
        let _ = std::fs::rename(&tmp, a);
        return Err(error);
    }
    Ok(())
}

/// Si el usuario puede escribir en `path` (crear, renombrar o borrar dentro si
/// es una carpeta).
pub fn is_writable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if meta.is_dir() {
        let probe = path.join(format!(".write-test-{}", std::process::id()));
        let ok = std::fs::File::create(&probe).is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    } else {
        !meta.permissions().readonly()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_folders() {
        let dir = std::env::temp_dir().join(format!("signalframe-swap-{}", std::process::id()));
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("version"), "1").unwrap();
        std::fs::write(b.join("version"), "2").unwrap();
        swap(&a, &b).unwrap();
        assert_eq!(std::fs::read_to_string(a.join("version")).unwrap(), "2");
        assert_eq!(std::fs::read_to_string(b.join("version")).unwrap(), "1");
        assert!(swap(&a, &dir.join("missing")).is_err());
        assert!(is_writable(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
