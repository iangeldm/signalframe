//! Lo que enseña un panel de chat: qué mensajes pasan su filtro y por dónde va
//! su desplazamiento. Cada panel tiene el suyo sobre el mismo `Chat`.

use super::{Badge, Change, Chat, ChatLine, Line, Message};
use crate::config::Platform;
use crate::i18n::tr;
use gpui_kit::component::message_scroller::MessageScrollerState;
use gpui_kit::*;
use std::collections::VecDeque;

/// De quién se ven los mensajes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Who {
    #[default]
    Everyone,
    /// Propietario, moderadores y VIP.
    Moderators,
    Subscribers,
    /// Los que nombran al canal.
    Mentions,
}

impl Who {
    pub const ALL: [Who; 4] = [Who::Everyone, Who::Moderators, Who::Subscribers, Who::Mentions];

    pub fn label(self) -> &'static str {
        match self {
            Who::Everyone => tr("Todos los mensajes", "All messages"),
            Who::Moderators => tr("Moderadores y VIP", "Moderators and VIPs"),
            Who::Subscribers => tr("Suscriptores y miembros", "Subscribers and members"),
            Who::Mentions => tr("Me mencionan", "Mentioning me"),
        }
    }
}

/// Sólo cambia lo que se ve en ese panel: ni el directo ni las fuentes «Chat».
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub platform: Option<Platform>,
    pub who: Who,
    /// En minúsculas.
    pub query: String,
}

impl Filter {
    /// `names`: los del canal en cada plataforma, en minúsculas.
    fn shows(&self, line: &Line, names: &[String]) -> bool {
        match line {
            // Un error es de quien está usando el panel: siempre se ve.
            Line::Error(_) => true,
            Line::Notice(text) => {
                self.platform.is_none() && self.who == Who::Everyone && text.to_lowercase().contains(&self.query)
            }
            Line::Message(message) => {
                self.platform.is_none_or(|p| p == message.platform)
                    && match self.who {
                        Who::Everyone => true,
                        Who::Moderators => message.badges.iter().any(is_moderator),
                        Who::Subscribers => message.badges.iter().any(is_subscriber),
                        Who::Mentions => mentions(message, names),
                    }
                    && (self.query.is_empty()
                        || message.text.to_lowercase().contains(&self.query)
                        || message.name.to_lowercase().contains(&self.query))
            }
        }
    }
}

fn is_moderator(badge: &Badge) -> bool {
    match badge {
        Badge::Owner | Badge::Moderator => true,
        Badge::Twitch((set, _)) => matches!(set.as_str(), "broadcaster" | "moderator" | "lead_moderator" | "vip"),
        _ => false,
    }
}

fn is_subscriber(badge: &Badge) -> bool {
    match badge {
        Badge::Member => true,
        Badge::Twitch((set, _)) => matches!(set.as_str(), "subscriber" | "founder"),
        _ => false,
    }
}

fn mentions(message: &Message, names: &[String]) -> bool {
    let text = message.text.to_lowercase();
    names.iter().any(|name| {
        // «@ana» no es «@anabel»: detrás del nombre no puede seguir otro.
        text.match_indices(&format!("@{name}")).any(|(at, found)| {
            !text[at + found.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        })
    })
}

pub struct ChatView {
    pub scroller: Entity<MessageScrollerState>,
    pub filter: Filter,
    /// Claves de las líneas que se ven, en orden.
    keys: VecDeque<u64>,
    /// Última línea ya revisada.
    seen: u64,
}

impl ChatView {
    pub fn new(chat: &Entity<Chat>, cx: &mut App) -> Self {
        let mut view = Self {
            scroller: cx.new(|cx| MessageScrollerState::new(0, cx)),
            filter: Filter::default(),
            keys: VecDeque::new(),
            seen: 0,
        };
        view.rebuild(chat, &[], cx);
        view
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn line<'a>(&self, ix: usize, chat: &'a Chat) -> Option<&'a ChatLine> {
        chat.line(*self.keys.get(ix)?)
    }

    /// Vuelve a elegir qué se ve, p. ej. al cambiar el filtro.
    pub fn rebuild(&mut self, chat: &Entity<Chat>, names: &[String], cx: &mut App) {
        self.keys.clear();
        self.seen = 0;
        self.take_new(chat, names, cx);
        let count = self.keys.len();
        self.scroller.update(cx, |s, cx| s.reset(count, cx));
    }

    /// Apunta las líneas que aún no se habían revisado; devuelve cuántas se ven.
    fn take_new(&mut self, chat: &Entity<Chat>, names: &[String], cx: &App) -> usize {
        let lines = chat.read(cx).lines();
        let before = self.keys.len();
        let from = lines.partition_point(|line| line.key <= self.seen);
        self.keys.extend(lines.range(from..).filter(|line| self.filter.shows(&line.line, names)).map(|line| line.key));
        self.seen = lines.back().map_or(self.seen, |line| line.key);
        self.keys.len() - before
    }

    pub fn apply(&mut self, change: &Change, chat: &Entity<Chat>, names: &[String], cx: &mut App) {
        match change {
            Change::Added => {
                let oldest = chat.read(cx).lines().front().map_or(0, |line| line.key);
                let gone = self.keys.partition_point(|key| *key < oldest);
                self.keys.drain(..gone);
                let added = self.take_new(chat, names, cx);
                self.scroller.update(cx, |s, cx| {
                    if gone > 0 {
                        s.splice(0..gone, 0, cx);
                    }
                    if added > 0 {
                        s.append(added, cx);
                    }
                });
            }
            Change::Reset => self.rebuild(chat, names, cx),
            Change::Sizes => self.scroller.update(cx, |s, cx| s.remeasure(cx)),
            Change::Line(key) => {
                if let Ok(ix) = self.keys.binary_search(key) {
                    self.scroller.update(cx, |s, cx| s.remeasure_items(ix..ix + 1, cx));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` también exporta un `test`.
    use core::prelude::v1::test;

    fn message(platform: Platform, name: &str, text: &str, badges: Vec<Badge>) -> Line {
        Line::Message(Message {
            platform,
            id: "1".into(),
            author: name.into(),
            name: name.into(),
            color: None,
            text: text.into(),
            action: false,
            badges,
            label: None,
            super_chat: None,
            emotes: Vec::new(),
            avatar: None,
        })
    }

    #[test]
    fn filters_by_platform_role_mention_and_text() {
        let twitch = |set: &str| vec![Badge::Twitch((set.into(), "1".into()))];
        let lines = [
            message(Platform::Twitch, "Ana", "hola @Canal!", twitch("vip")),
            message(Platform::YouTube, "Luis", "Qué JUEGO es", vec![Badge::Member]),
            message(Platform::Kick, "Eva", "hola @canal_fan", vec![Badge::Moderator]),
            Line::Notice("Kick · juego nuevo".into()),
            Line::Error("no se pudo".into()),
        ];
        let names = ["canal".to_string()];
        let shown = |filter: Filter| -> Vec<usize> { (0..5).filter(|ix| filter.shows(&lines[*ix], &names)).collect() };
        let base = Filter::default;
        assert_eq!(shown(base()), [0, 1, 2, 3, 4]);
        assert_eq!(shown(Filter { platform: Some(Platform::Kick), ..base() }), [2, 4]);
        assert_eq!(shown(Filter { who: Who::Moderators, ..base() }), [0, 2, 4]);
        assert_eq!(shown(Filter { who: Who::Subscribers, ..base() }), [1, 4]);
        assert_eq!(shown(Filter { who: Who::Mentions, ..base() }), [0, 4]);
        assert_eq!(shown(Filter { query: "juego".into(), ..base() }), [1, 3, 4]);
        assert_eq!(shown(Filter { query: "eva".into(), ..base() }), [2, 4], "también por nombre");
    }

    #[gpui_kit::test]
    fn each_view_follows_the_chat_with_its_own_filter(cx: &mut TestAppContext) {
        let (_, main) = crate::ui::ui_tests::open(cx);
        let chat = main.read_with(cx, |m, _| m.chat.clone());
        let (mut all, mut kick) = cx.update(|cx| (ChatView::new(&chat, cx), ChatView::new(&chat, cx)));
        kick.filter.platform = Some(Platform::Kick);
        let push = |cx: &mut TestAppContext, count: usize| {
            chat.update(cx, |c, cx| {
                c.push_batch((0..count).map(|n| {
                    message(if n % 2 == 0 { Platform::Kick } else { Platform::Twitch }, "Ana", "hola", Vec::new())
                }), cx);
            });
        };
        push(cx, 10);
        cx.update(|cx| {
            for view in [&mut all, &mut kick] {
                view.apply(&Change::Added, &chat, &[], cx);
                // Repetirlo no duplica nada: puede llegar un aviso de algo ya visto.
                view.apply(&Change::Added, &chat, &[], cx);
            }
            assert_eq!((all.len(), kick.len()), (10, 5));
        });
        // Más de los que se conservan: los antiguos salen también de las vistas.
        push(cx, 498);
        cx.update(|cx| {
            for view in [&mut all, &mut kick] {
                view.apply(&Change::Added, &chat, &[], cx);
                assert_eq!(view.scroller.read(cx).item_count(), view.len());
            }
            assert_eq!((all.len(), kick.len()), (500, 250));
        });
        chat.update(cx, |c, cx| c.remove_platform(Platform::Kick, cx));
        cx.update(|cx| {
            kick.apply(&Change::Reset, &chat, &[], cx);
            assert!(kick.is_empty());
        });
        main.update(cx, |m, _| m.engine.shutdown());
    }
}
