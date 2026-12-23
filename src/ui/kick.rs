//! Kick en la interfaz: lee el chat del canal puesto en Ajustes → Emisión, sin
//! cuenta. Sus mensajes van al chat combinado.

use super::accounts::blocking_named;
use super::chat::{self as combined, Badge, Chat, Label, Line};
use super::main_view::MainView;
use super::AppIcon;
use crate::config::Platform;
use crate::i18n::tr;
use crate::kick::chat::{self, Event, NoticeKind, Role, Status};
use gpui_kit::*;
use std::time::Duration;

const VIEWERS_EVERY: Duration = Duration::from_secs(60);

pub struct Kick {
    main: WeakEntity<MainView>,
    chat: Entity<Chat>,
    /// Canal que se está leyendo.
    pub reading: Option<String>,
    /// Cambia con el canal: descarta lo que llegue del anterior.
    session: u64,
    connection: Option<chat::ChatHandle>,
    pub status: Status,
}

impl Kick {
    pub fn new(main: WeakEntity<MainView>, chat: Entity<Chat>) -> Self {
        Self { main, chat, reading: None, session: 0, connection: None, status: Status::Connecting }
    }

    /// Lee el chat de `channel` (vacío: deja de leerlo).
    pub fn read_channel(&mut self, channel: &str, cx: &mut Context<Self>) {
        let channel = Some(crate::kick::channel_name(channel)).filter(|c| !c.is_empty());
        if channel == self.reading {
            return;
        }
        self.session += 1;
        self.connection = None;
        self.reading = channel.clone();
        self.status = Status::Connecting;
        self.chat.update(cx, |c, cx| c.remove_platform(Platform::Kick, cx));
        self.set_viewers(None, cx);
        // Los tests nunca hablan con Kick.
        if let Some(channel) = channel.filter(|_| !cfg!(test)) {
            let (tx, rx) = combined::events();
            self.connection = Some(chat::connect(channel.clone(), tx));
            let session = self.session;
            combined::forward_events(rx, cx, move |this| this.session == session, |this, events, cx| this.on_events(events, cx));
            self.watch_viewers(channel, cx);
        }
        cx.notify();
    }

    /// Espectadores: como en Twitch, sólo se preguntan mientras SignalFrame emite.
    fn watch_viewers(&self, channel: String, cx: &mut Context<Self>) {
        let session = self.session;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(VIEWERS_EVERY).await;
                let streaming = this.update(cx, |this, cx| {
                    (this.session == session).then(|| this.main.upgrade().is_some_and(|m| m.read(cx).engine.is_streaming()))
                });
                let Ok(Some(streaming)) = streaming else { break };
                let viewers = if streaming {
                    let channel = channel.clone();
                    blocking_named("kick-api", move || crate::kick::channel(&channel)).await.map(|c| c.and_then(|c| c.viewers))
                } else {
                    Ok(None)
                };
                let viewers = viewers.unwrap_or_else(|e| {
                    log::warn!("Kick: no se pudieron leer los espectadores: {e:#}");
                    None
                });
                this.update(cx, |this, cx| {
                    if this.session == session {
                        this.set_viewers(viewers, cx);
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    fn set_viewers(&self, viewers: Option<u64>, cx: &mut App) {
        if let Some(main) = self.main.upgrade() {
            main.update(cx, |m, cx| m.set_viewers(Platform::Kick, viewers, cx));
        }
    }

    pub fn on_events(&mut self, events: impl IntoIterator<Item = Event>, cx: &mut Context<Self>) {
        let mut lines = Vec::new();
        for event in events {
            // Lo que borra se aplica a los mensajes de antes: primero se añaden.
            if matches!(event, Event::Delete(_) | Event::Ban(_) | Event::Clear) && !lines.is_empty() {
                let batch = std::mem::take(&mut lines);
                self.chat.update(cx, |c, cx| c.push_batch(batch, cx));
            }
            match event {
                Event::Status(status) => self.status = status,
                Event::Message(message) => lines.push(Line::Message(to_message(message))),
                Event::Notice(kind, text) => lines.push(Line::Message(notice(kind, text))),
                Event::Delete(id) => self.mark_deleted(|m| m.id == id, cx),
                Event::Ban(slug) => {
                    let author = author(&slug);
                    self.mark_deleted(|m| m.author == author, cx);
                }
                Event::Clear => {
                    self.mark_deleted(|_| true, cx);
                    lines.push(Line::Notice(tr("Un moderador ha vaciado el chat de Kick", "A moderator cleared the Kick chat").into()));
                }
            }
        }
        if !lines.is_empty() {
            self.chat.update(cx, |c, cx| c.push_batch(lines, cx));
        }
        cx.notify();
    }

    fn mark_deleted(&self, matches: impl Fn(&combined::Message) -> bool, cx: &mut App) {
        self.chat.update(cx, |c, cx| c.mark_deleted(|m| m.platform == Platform::Kick && matches(m), cx));
    }
}

/// Un mismo nombre puede ser de personas distintas en Kick y en Twitch: las
/// fotos se guardan por autor, así que el de Kick lleva prefijo.
const AUTHOR: &str = "kick:";

fn author(slug: &str) -> String {
    format!("{AUTHOR}{slug}")
}

/// Dirección de la foto del autor de un mensaje de Kick.
pub fn avatar(author: &str) -> anyhow::Result<String> {
    crate::kick::avatar(author.strip_prefix(AUTHOR).unwrap_or(author))
}

fn to_message(m: chat::Message) -> combined::Message {
    combined::Message {
        platform: Platform::Kick,
        id: m.id,
        author: author(&m.slug),
        name: m.name,
        color: m.color,
        text: m.text,
        action: false,
        badges: m
            .roles
            .into_iter()
            .map(|role| match role {
                Role::Owner => Badge::Owner,
                Role::Moderator => Badge::Moderator,
                Role::Subscriber => Badge::Member,
                Role::Verified => Badge::Verified,
            })
            .collect(),
        label: None,
        super_chat: None,
        emotes: m.emotes.into_iter().map(|(range, id)| combined::Emote { range, url: chat::emote_url(id) }).collect(),
        avatar: None,
    }
}

/// Aviso con el logo de Kick y su cabecera, sin texto: no se puede poner en el directo.
fn notice(kind: NoticeKind, text: String) -> combined::Message {
    let (icon, color) = match kind {
        NoticeKind::Subscription => (AppIcon::Star, 0x53FC18),
        NoticeKind::Gift => (AppIcon::Gift, 0x53FC18),
        NoticeKind::Raid => (AppIcon::Users, 0x53FC18),
    };
    combined::Message {
        platform: Platform::Kick,
        id: String::new(),
        author: String::new(),
        name: String::new(),
        color: None,
        text: String::new(),
        action: false,
        badges: Vec::new(),
        label: Some(Label { icon, text, color }),
        super_chat: None,
        emotes: Vec::new(),
        avatar: None,
    }
}
