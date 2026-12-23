//! Integración con Twitch: inicio de sesión, clave de emisión, información del
//! canal (Helix) y chat (IRC).

pub mod api;
pub mod chat;
pub mod commands;
pub mod http;

/// Client ID puesto en Ajustes → Emisión (vacío: ninguno). Manda sobre los demás.
static CONFIGURED: parking_lot::RwLock<String> = parking_lot::RwLock::new(String::new());

pub fn set_client_id(id: &str) {
    id.trim().clone_into(&mut CONFIGURED.write());
}

/// Nombre de canal a partir de lo que se escriba: «midudev», «@midudev» o su URL.
pub fn channel_name(text: &str) -> String {
    let text = text.trim().trim_end_matches('/');
    let name = text.rsplit('/').next().unwrap_or(text).trim_start_matches('@');
    // Sólo lo que Twitch admite: va tal cual en una línea IRC.
    let valid = !name.is_empty() && name.len() <= 25 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if valid { name.to_lowercase() } else { String::new() }
}

/// Client ID de la aplicación registrada en <https://dev.twitch.tv/console/apps>
/// (tipo de cliente «Público», categoría «Broadcasting Suite»). No es secreto,
/// pero no va en el código: así una copia compilada por otros no se presenta en
/// Twitch como esta app. Se fija al compilar (`SIGNALFRAME_TWITCH_CLIENT_ID` en el
/// entorno o en `.env.local`, ver `build.rs`) o al ejecutar con esa variable.
pub fn client_id() -> Option<String> {
    // Los tests nunca hablan con Twitch.
    if cfg!(test) {
        return None;
    }
    Some(CONFIGURED.read().clone())
        .filter(|id| !id.is_empty())
        .or_else(|| std::env::var("SIGNALFRAME_TWITCH_CLIENT_ID").ok())
        .or_else(|| option_env!("SIGNALFRAME_TWITCH_CLIENT_ID").map(str::to_string))
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::channel_name;

    #[test]
    fn channel_names_come_from_names_handles_and_urls() {
        for text in ["midudev", " @MiduDev ", "https://www.twitch.tv/midudev", "twitch.tv/midudev/"] {
            assert_eq!(channel_name(text), "midudev");
        }
        for text in ["", "dos palabras", "a\r\nJOIN #otro", "ñandú"] {
            assert_eq!(channel_name(text), "");
        }
    }
}
