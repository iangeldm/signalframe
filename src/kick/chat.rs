//! Conexión al chat de un canal de Kick (websocket de Pusher) y sus mensajes.

use super::socket::WebSocket;
use crate::i18n::tr;
use anyhow::{Context as _, Result, bail};
use serde_json::{Value, json};
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Lo que tarda como mucho en enterarse de que hay que parar.
const POLL: Duration = Duration::from_millis(500);
/// Sin noticias del servidor en este tiempo, se le pregunta si sigue ahí…
const PING_AFTER: Duration = Duration::from_secs(60);
/// …y si no contesta en este otro, se conecta de nuevo.
const PONG_WAIT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Connecting,
    Connected,
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Owner,
    Moderator,
    Subscriber,
    Verified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    Subscription,
    Gift,
    Raid,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: String,
    /// Nombre en su dirección (kick.com/…): identifica al autor.
    pub slug: String,
    pub name: String,
    pub color: Option<u32>,
    pub text: String,
    pub roles: Vec<Role>,
    /// Emoticonos en orden: qué parte de `text` ocupan (en bytes) y su id.
    pub emotes: Vec<(Range<usize>, u64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Status(Status),
    Message(Message),
    /// Suscripción, regalo o un canal que trae a su público.
    Notice(NoticeKind, String),
    Delete(String),
    /// Expulsado: se borran sus mensajes.
    Ban(String),
    Clear,
}

/// Conexión activa. Al soltarla se cierra.
pub struct ChatHandle {
    stop: Arc<AtomicBool>,
}

impl Drop for ChatHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Lee el chat de `channel` (ver `super::channel_name`) hasta que se suelta.
pub fn connect(channel: String, events: async_channel::Sender<Event>) -> ChatHandle {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    platform::process::spawn_detached("kick-chat", move || {
        let over = || stopped.load(Ordering::Relaxed) || events.is_closed();
        let mut backoff = Duration::from_secs(2);
        while !over() {
            let _ = events.send_blocking(Event::Status(Status::Connecting));
            let started = Instant::now();
            let Err(e) = session(&channel, &events, &over) else { break };
            if over() {
                break;
            }
            log::warn!("Chat de Kick: {e:#}");
            let _ = events.send_blocking(Event::Status(Status::Error(format!("{e:#}"))));
            if started.elapsed() > Duration::from_secs(60) {
                backoff = Duration::from_secs(2);
            }
            let until = Instant::now() + backoff;
            while Instant::now() < until && !over() {
                std::thread::sleep(POLL);
            }
            backoff = (backoff * 2).min(Duration::from_secs(60));
        }
    });
    ChatHandle { stop }
}

fn session(name: &str, events: &async_channel::Sender<Event>, over: &dyn Fn() -> bool) -> Result<()> {
    let channel = super::channel(name)?
        .with_context(|| trf!("No existe el canal «{name}» en Kick", "There's no “{name}” channel on Kick"))?;
    let (host, path) = super::connection(channel.id)?;
    let mut socket = WebSocket::connect(&host, &path, POLL)?;
    let mut ping_sent: Option<Instant> = None;
    while !over() {
        let Some(text) = socket.read()? else {
            match ping_sent {
                Some(at) if socket.last_data > at => ping_sent = None,
                Some(at) if at.elapsed() > PONG_WAIT => {
                    bail!("{}", tr("El chat dejó de responder", "The chat stopped responding"))
                }
                Some(_) => {}
                None if socket.last_data.elapsed() > PING_AFTER => {
                    socket.send(r#"{"event":"pusher:ping","data":{}}"#)?;
                    ping_sent = Some(Instant::now());
                }
                None => {}
            }
            continue;
        };
        let Ok(message) = serde_json::from_str::<Value>(&text) else { continue };
        let kind = message["event"].as_str().unwrap_or_default();
        // El contenido suele venir como texto con JSON dentro.
        let data = match &message["data"] {
            Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
            other => other.clone(),
        };
        match kind {
            "pusher:connection_established" => {
                let room = format!("chatrooms.{}.v2", channel.chatroom);
                socket.send(&json!({ "event": "pusher:subscribe", "data": { "auth": "", "channel": room } }).to_string())?;
            }
            "pusher_internal:subscription_succeeded" => {
                let _ = events.send_blocking(Event::Status(Status::Connected));
            }
            "pusher:ping" => socket.send(r#"{"event":"pusher:pong","data":{}}"#)?,
            "pusher:error" => bail!("{}", data["message"].as_str().unwrap_or("pusher:error")),
            _ => {
                if let Some(event) = parse_event(kind, &data) {
                    let _ = events.send_blocking(event);
                }
            }
        }
    }
    Ok(())
}

/// Evento del chat a partir de su nombre (`App\Events\…`) y su contenido.
fn parse_event(kind: &str, data: &Value) -> Option<Event> {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    Some(match kind.rsplit('\\').next()? {
        "ChatMessageEvent" => Event::Message(parse_message(data)?),
        "MessageDeletedEvent" => Event::Delete(text(&data["message"]["id"])?),
        "UserBannedEvent" => Event::Ban(text(&data["user"]["slug"])?),
        "ChatroomClearEvent" => Event::Clear,
        "SubscriptionEvent" => {
            let (name, months) = (text(&data["username"])?, data["months"].as_u64().unwrap_or(1));
            Event::Notice(
                NoticeKind::Subscription,
                match months {
                    0 | 1 => trf!("{name} se ha suscrito", "{name} subscribed"),
                    _ => trf!("{name} lleva {months} meses suscrito", "{name} has been subscribed for {months} months"),
                },
            )
        }
        "GiftedSubscriptionsEvent" => {
            let (name, count) = (text(&data["gifter_username"])?, data["gifted_usernames"].as_array()?.len());
            Event::Notice(
                NoticeKind::Gift,
                match count {
                    1 => trf!("{name} ha regalado una suscripción", "{name} gifted a subscription"),
                    _ => trf!("{name} ha regalado {count} suscripciones", "{name} gifted {count} subscriptions"),
                },
            )
        }
        "StreamHostEvent" => {
            let (name, count) = (text(&data["host_username"])?, data["number_viewers"].as_u64().unwrap_or(0));
            Event::Notice(NoticeKind::Raid, trf!("{name} llega con {count} espectadores", "{name} is here with {count} viewers"))
        }
        _ => return None,
    })
}

fn parse_message(data: &Value) -> Option<Message> {
    let sender = &data["sender"];
    let identity = &sender["identity"];
    let badges = identity["badges"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut roles = Vec::new();
    for badge in badges {
        let role = match badge["type"].as_str().unwrap_or_default() {
            "broadcaster" => Role::Owner,
            "moderator" => Role::Moderator,
            "subscriber" | "founder" => Role::Subscriber,
            "verified" => Role::Verified,
            _ => continue,
        };
        if !roles.contains(&role) {
            roles.push(role);
        }
    }
    let (text, emotes) = split_emotes(data["content"].as_str()?);
    Some(Message {
        id: data["id"].as_str()?.to_owned(),
        slug: sender["slug"].as_str()?.to_owned(),
        name: sender["username"].as_str()?.to_owned(),
        color: identity["color"].as_str().and_then(crate::config::parse_hex_color),
        text,
        roles,
        emotes,
    })
}

/// `[emote:37226:KEKW]` → «KEKW», con la parte que ocupa y su id.
fn split_emotes(content: &str) -> (String, Vec<(Range<usize>, u64)>) {
    let (mut text, mut emotes) = (String::with_capacity(content.len()), Vec::new());
    let mut rest = content;
    while let Some(start) = rest.find("[emote:") {
        let (before, tail) = rest.split_at(start);
        text.push_str(before);
        let parsed = tail.find(']').and_then(|end| {
            let (id, name) = tail["[emote:".len()..end].split_once(':')?;
            Some((end, id.parse::<u64>().ok()?, if name.is_empty() { "emote" } else { name }))
        });
        let Some((end, id, name)) = parsed else {
            // No era un emoticono: se deja como está.
            text.push('[');
            rest = &tail[1..];
            continue;
        };
        let from = text.len();
        text.push_str(name);
        emotes.push((from..text.len(), id));
        rest = &tail[end + 1..];
    }
    text.push_str(rest);
    (text, emotes)
}

pub fn emote_url(id: u64) -> String {
    format!("https://files.kick.com/emotes/{id}/fullsize")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Con la forma de los que manda Kick (los datos son inventados).
    const MESSAGE: &str = r##"{"id":"a901281c","chatroom_id":7,"content":"hola [emote:37226:KEKW][emote:1:]!","type":"reply",
        "created_at":"2026-12-23T16:51:11+00:00","sender":{"id":5,"username":"Ana_Dev","slug":"ana-dev","identity":{"color":"#31D6C2",
        "badges":[{"type":"moderator","text":"Moderator","sort_order":12},{"type":"subscriber","text":"Subscriber","count":9,"sort_order":9},
        {"type":"sub_gifter","text":"Sub Gifter","count":3}],"badges_v2":[]}},"metadata":{"message_ref":"1"},"thread_parent_id":"x"}"##;

    fn event(kind: &str, data: &str) -> Option<Event> {
        parse_event(kind, &serde_json::from_str(data).unwrap())
    }

    #[test]
    fn reads_messages_with_roles_and_emotes() {
        let Some(Event::Message(message)) = event(r"App\Events\ChatMessageEvent", MESSAGE) else { panic!() };
        assert_eq!((message.name.as_str(), message.slug.as_str(), message.color), ("Ana_Dev", "ana-dev", Some(0x31D6C2)));
        assert_eq!(message.text, "hola KEKWemote!");
        assert_eq!(message.emotes, [(5..9, 37226), (9..14, 1)]);
        assert_eq!(message.roles, [Role::Moderator, Role::Subscriber]);
        assert_eq!(event(r"App\Events\ChatMessageEvent", r#"{"id":"1"}"#), None, "incompleto: se ignora");
    }

    #[test]
    fn text_that_looks_like_an_emote_is_kept() {
        for text in ["[emote:", "[emote:x:y]", "[emote:12]", "ñ [emote:9 sin cerrar"] {
            assert_eq!(split_emotes(text), (text.to_owned(), vec![]));
        }
    }

    #[test]
    fn reads_moderation_and_notices() {
        assert_eq!(event(r"App\Events\MessageDeletedEvent", r#"{"id":"x","message":{"id":"m1"}}"#), Some(Event::Delete("m1".into())));
        assert_eq!(
            event(r"App\Events\UserBannedEvent", r#"{"user":{"id":5,"slug":"troll"},"permanent":false,"duration":5}"#),
            Some(Event::Ban("troll".into()))
        );
        assert_eq!(event(r"App\Events\ChatroomClearEvent", "{}"), Some(Event::Clear));
        let gift = event(r"App\Events\GiftedSubscriptionsEvent", r#"{"gifter_username":"Ana","gifted_usernames":["a","b"]}"#);
        assert!(matches!(gift, Some(Event::Notice(NoticeKind::Gift, text)) if text.contains("Ana") && text.contains('2')));
        assert_eq!(event(r"App\Events\PollUpdateEvent", "{}"), None);
    }

    /// Contra el Kick de verdad: `cargo test kick_answers -- --ignored`.
    #[test]
    #[ignore = "necesita internet y un canal en directo"]
    fn kick_answers() {
        let name = std::env::var("KICK_CHANNEL").unwrap_or_else(|_| "xqc".into());
        let (tx, rx) = async_channel::unbounded();
        let handle = connect(name, tx);
        let until = Instant::now() + Duration::from_secs(25);
        let (mut connected, mut messages) = (false, 0);
        while Instant::now() < until && messages < 5 {
            match rx.try_recv() {
                Ok(Event::Status(Status::Connected)) => connected = true,
                Ok(Event::Status(Status::Error(e))) => panic!("{e}"),
                Ok(Event::Message(_)) => messages += 1,
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        drop(handle);
        assert!(connected && messages > 0, "conectado: {connected}, mensajes: {messages}");
    }
}
