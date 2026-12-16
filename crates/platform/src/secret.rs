//! Secretos en disco (claves de emisión, tokens) cifrados con DPAPI: sólo los
//! puede descifrar el mismo usuario de Windows en el mismo equipo.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};

/// Marca de un valor cifrado; lo que no la lleva es texto plano (perfiles antiguos).
const PREFIX: &str = "dpapi:";

/// `text` cifrado, como texto. `None` si Windows no puede cifrarlo.
pub fn protect(text: &str) -> Option<String> {
    let data = crypt(text.as_bytes(), true)?;
    Some(PREFIX.chars().chain(data.iter().flat_map(|b| format!("{b:02x}").chars().collect::<Vec<_>>())).collect())
}

/// El texto original de un valor guardado. Sin la marca se devuelve tal cual;
/// `None` si está cifrado por otro usuario o equipo, o está dañado.
pub fn reveal(stored: &str) -> Option<String> {
    let Some(hex) = stored.strip_prefix(PREFIX) else { return Some(stored.to_string()) };
    if hex.len() % 2 != 0 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let data: Vec<u8> = (0..hex.len()).step_by(2).filter_map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect();
    String::from_utf8(crypt(&data, false)?).ok()
}

fn crypt(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(data.len()).ok()?, pbData: data.as_ptr().cast_mut() };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: `input` apunta a `data`, vivo durante la llamada y que DPAPI sólo
    // lee; `output` lo reserva DPAPI y se libera con LocalFree tras copiarlo.
    unsafe {
        if encrypt {
            CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output).ok()?;
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output).ok()?;
        }
        let copy = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Some(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_and_reveals() {
        let stored = protect("live_123_clave").unwrap();
        assert!(stored.starts_with(PREFIX) && !stored.contains("clave"));
        assert_eq!(reveal(&stored).as_deref(), Some("live_123_clave"));
        assert_eq!(reveal("sin cifrar").as_deref(), Some("sin cifrar"));
        assert_eq!(reveal("dpapi:zz"), None);
        assert_eq!(reveal("dpapi:00ff"), None);
    }
}
