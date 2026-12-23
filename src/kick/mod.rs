//! Chat y espectadores de Kick, sólo lectura y sin cuenta.
//!
//! Kick no ofrece una API pública para leer el chat desde una aplicación de
//! escritorio (la oficial avisa a un servidor propio), así que se usa la misma
//! que su página web. Puede cambiar sin aviso: cualquier fallo se queda aquí y
//! se enseña en el panel del chat, sin afectar al resto.

pub mod chat;
mod socket;

use crate::i18n::tr;
use crate::twitch::http::{self, Body};
use anyhow::{Context as _, Result, bail};
use serde_json::{Value, json};

/// Canal a partir de lo que se escriba: «ana», «@ana» o «kick.com/ana».
pub fn channel_name(text: &str) -> String {
    let text = text.trim().trim_end_matches('/');
    let name = text.rsplit('/').next().unwrap_or(text).trim_start_matches('@');
    // Va tal cual en una dirección: sólo lo que Kick admite.
    let valid = !name.is_empty() && name.len() <= 50 && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    if valid { name.to_lowercase() } else { String::new() }
}

/// Lo que se necesita de un canal.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    id: u64,
    chatroom: u64,
    /// `None` si no está en directo.
    pub viewers: Option<u64>,
    avatar: Option<String>,
}

fn parse_channel(value: &Value) -> Option<Channel> {
    let live = &value["livestream"];
    Some(Channel {
        id: value["id"].as_u64()?,
        chatroom: value["chatroom"]["id"].as_u64()?,
        viewers: live["viewer_count"].as_u64().filter(|_| live["is_live"].as_bool() == Some(true)),
        avatar: value["user"]["profile_pic"].as_str().map(str::to_owned),
    })
}

/// Datos públicos de un canal. `Ok(None)` si no existe.
pub fn channel(name: &str) -> Result<Option<Channel>> {
    // La dirección de «Ana_Dev» puede ser «ana_dev» o «ana-dev», según el canal.
    match find_channel(name)? {
        None if name.contains('_') => find_channel(&name.replace('_', "-")),
        found => Ok(found),
    }
}

fn find_channel(name: &str) -> Result<Option<Channel>> {
    let resp = http::request("GET", &format!("https://kick.com/api/v2/channels/{name}"), &[], Body::None)?;
    match resp.status {
        404 => return Ok(None),
        403 | 429 => bail!("{}", tr("Kick no deja leer el canal ahora mismo", "Kick won't allow reading the channel right now")),
        _ if !resp.ok() => bail!("{}", trf!("Kick respondió con un error ({})", "Kick returned an error ({})", resp.status)),
        _ => {}
    }
    parse_channel(&resp.json()?).map(Some).context(tr("Respuesta de Kick inesperada", "Unexpected response from Kick"))
}

/// Dirección de la foto de un usuario.
pub fn avatar(name: &str) -> Result<String> {
    channel(name)?.and_then(|c| c.avatar).context(tr("sin foto", "no picture"))
}

/// Dónde se conecta el chat: (servidor, ruta). Kick cambia la clave de vez en
/// cuando, así que se pide en cada conexión.
fn connection(channel: u64) -> Result<(String, String)> {
    let id: String = crate::youtube::pkce::random_bytes::<16>().iter().map(|b| format!("{b:02x}")).collect();
    let body = json!({
        "client": { "id": id, "type": "web" },
        "capabilities": { "accepted_providers": [{ "provider": "pusher" }] },
    });
    let url = format!("https://web.kick.com/api/v1/realtime/channels/{channel}/chat/connection");
    let resp = http::request("POST", &url, &[], Body::Json(&body))?;
    if !resp.ok() {
        bail!("{}", trf!("Kick no da acceso al chat ({})", "Kick isn't giving access to the chat ({})", resp.status));
    }
    parse_connection(&resp.json()?).context(tr("Kick ha cambiado la conexión de su chat", "Kick has changed its chat connection"))
}

fn parse_connection(value: &Value) -> Option<(String, String)> {
    let connections = value["data"]["connections"].as_array()?;
    let credentials = &connections.iter().find(|c| c["provider"] == "pusher")?["credentials"];
    let plain = |v: &Value| v.as_str().filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).map(str::to_owned);
    let (key, cluster) = (plain(&credentials["app_key"])?, plain(&credentials["cluster"])?);
    Some((format!("ws-{cluster}.pusher.com"), format!("/app/{key}?protocol=7&client=signalframe&version=1.0&flash=false")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_names_come_from_names_handles_and_urls() {
        for text in ["ana_dev", " @Ana_Dev ", "https://kick.com/ana_dev", "kick.com/ana_dev/"] {
            assert_eq!(channel_name(text), "ana_dev");
        }
        assert_eq!(channel_name("kick.com/ana-dev"), "ana-dev");
        for text in ["", "dos palabras", "a?b=1", "../x y"] {
            assert_eq!(channel_name(text), "");
        }
    }

    #[test]
    fn reads_the_channel_and_the_connection() {
        let live = json!({
            "id": 5, "slug": "ana", "chatroom": { "id": 7 }, "user": { "profile_pic": "https://files.kick.com/a.webp" },
            "livestream": { "is_live": true, "viewer_count": 321 },
        });
        let expected = Channel { id: 5, chatroom: 7, viewers: Some(321), avatar: Some("https://files.kick.com/a.webp".into()) };
        assert_eq!(parse_channel(&live), Some(expected));
        let offline = json!({ "id": 5, "chatroom": { "id": 7 }, "user": { "profile_pic": null }, "livestream": null });
        assert_eq!(parse_channel(&offline).unwrap().viewers, None);
        assert_eq!(parse_channel(&json!({ "message": "x" })), None);

        let connection = |key: &str| json!({ "data": { "connections": [
            { "provider": "centrifugo", "credentials": { "url": "wss://x" } },
            { "provider": "pusher", "credentials": { "app_key": key, "cluster": "us2" } },
        ] } });
        let (host, path) = parse_connection(&connection("34bf")).unwrap();
        assert_eq!(host, "ws-us2.pusher.com");
        assert!(path.starts_with("/app/34bf?protocol=7"));
        assert_eq!(parse_connection(&connection("a\r\nHost: x")), None, "nada que se cuele en la petición");
    }
}
