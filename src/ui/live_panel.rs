//! Panel lateral: el chat combinado de Twitch, YouTube y Kick, con sus filtros,
//! y la información del stream de Twitch.

use super::chat::view::{ChatView, Filter, Who};
use super::chat::{self, Chat};
use super::kick::Kick;
use super::main_view::MainView;
use super::lucide;
use super::twitch::{Twitch, languages};
use super::youtube::YouTube;
use super::{AppIcon, palette};
use crate::config::Platform;
use crate::i18n::tr;
use crate::twitch::api;
use crate::kick::chat::Status as KickStatus;
use crate::twitch::chat::ChatStatus;
use crate::twitch::commands;
use crate::youtube::chat::Status as YtStatus;
use super::White as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Escape, IndentInline, Input, InputEvent, InputState, MoveDown, MoveUp, Position};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::message_scroller::MessageScroller;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

pub const PANEL_WIDTH: f32 = 340.;

/// Botón de la barra superior que muestra u oculta el panel.
pub fn toggle_button(selected: bool) -> Button {
    Button::new("toggle-chat-panel")
        .ghost()
        .small()
        .icon(AppIcon::MessageSquare.icon())
        .selected(selected)
        .tooltip(tr("Panel de chat e información del stream", "Chat and stream info panel"))
}

/// A qué chats se envía lo que se escribe (si están los dos conectados).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendTarget {
    All,
    Twitch,
    YouTube,
}

impl SendTarget {
    fn label(self) -> &'static str {
        match self {
            SendTarget::All => tr("Twitch y YouTube", "Twitch and YouTube"),
            SendTarget::Twitch => tr("Sólo Twitch", "Twitch only"),
            SendTarget::YouTube => tr("Sólo YouTube", "YouTube only"),
        }
    }
}

/// Textos de ejemplo de los campos: mensaje, título, categoría, etiquetas y búsqueda.
fn placeholders() -> [&'static str; 5] {
    [
        tr("Enviar un mensaje", "Send a message"),
        tr("Título del directo", "Stream title"),
        tr("Busca una categoría", "Search for a category"),
        tr("Español, programacion", "English, programming"),
        tr("Buscar en el chat", "Search the chat"),
    ]
}

/// Aviso de sesión caducada de cualquiera de los chats.
fn session_expired() -> &'static str {
    tr("Sesión caducada: vuelve a conectar en Ajustes → Emisión", "Session expired: reconnect in Settings → Stream")
}

pub struct LivePanel {
    main: Entity<MainView>,
    chat: Entity<Chat>,
    /// Lo que enseña este panel del chat.
    view: ChatView,
    twitch: Entity<Twitch>,
    youtube: Entity<YouTube>,
    kick: Entity<Kick>,
    /// Mensaje sobre el que se ha pulsado el ratón por última vez.
    pressed_row: Rc<Cell<Option<u64>>>,
    /// En su propia ventana, sin las medidas ni la cabecera del panel.
    detached: bool,
    tab: usize,
    target: SendTarget,
    message: Entity<InputState>,
    title: Entity<InputState>,
    category: Entity<InputState>,
    tags: Entity<InputState>,
    search: Entity<InputState>,
    language: String,
    /// Categoría elegida de la lista de resultados (la del canal al cargar).
    category_pick: Option<api::Category>,
    results: Vec<api::Category>,
    searching: bool,
    search_seq: u64,
    loaded_revision: u64,
    form_error: Option<String>,
    /// Los que se enseñan junto a cada plataforma.
    viewers: super::viewers::Shown,
    /// Sugerencia de comando seleccionada y si el usuario cerró la lista (Esc).
    suggestion_ix: usize,
    suggestions_dismissed: bool,
    /// Idioma de los textos de ejemplo de los campos (`true`: inglés). Se
    /// rehacen al pintar si ha cambiado.
    placeholders_english: bool,
    /// Veces que se ha construido (para comprobar qué se repinta).
    #[cfg(test)]
    renders: usize,
    _subs: Vec<Subscription>,
}

impl LivePanel {
    pub fn new(
        main: Entity<MainView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (chat, twitch, youtube, kick) =
            main.read_with(cx, |m, _| (m.chat.clone(), m.twitch.clone(), m.youtube.clone(), m.kick.clone()));
        let [message_hint, title_hint, category_hint, tags_hint, search_hint] = placeholders();
        let message = cx.new(|cx| InputState::new(window, cx).placeholder(message_hint));
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(title_hint));
        let category = cx.new(|cx| InputState::new(window, cx).placeholder(category_hint));
        let tags = cx.new(|cx| InputState::new(window, cx).placeholder(tags_hint));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(search_hint));
        let _subs = vec![
            cx.observe(&chat, |_, _, cx| cx.notify()),
            cx.subscribe(&chat, |this: &mut Self, chat, change: &chat::Change, cx| {
                let names = this.channel_names(cx);
                this.view.apply(change, &chat, &names, cx);
            }),
            cx.observe(&kick, |_, _, cx| cx.notify()),
            // `MainView` avisa de muchas cosas: el chat sólo se repinta si cambian los espectadores.
            cx.observe(&main, |this: &mut Self, main, cx| {
                let viewers = main.read(cx).viewers_shown(cx);
                if viewers != this.viewers {
                    this.viewers = viewers;
                    cx.notify();
                }
            }),
            cx.subscribe(&search, |this: &mut Self, search, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let query = search.read(cx).value().trim().to_lowercase();
                    this.set_filter(Filter { query, ..this.view.filter.clone() }, cx);
                }
            }),
            cx.observe(&youtube, |_, _, cx| cx.notify()),
            cx.observe_in(&twitch, window, |this: &mut Self, twitch, window, cx| {
                this.sync_form(&twitch, window, cx);
                cx.notify();
            }),
            cx.subscribe_in(&message, window, |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.on_enter(window, cx),
                InputEvent::Change => {
                    this.suggestion_ix = 0;
                    this.suggestions_dismissed = false;
                    cx.notify();
                }
                _ => {}
            }),
            cx.subscribe_in(&category, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.category_changed(window, cx);
                }
            }),
            cx.subscribe_in(&title, window, |_, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            main,
            view: ChatView::new(&chat, cx),
            chat,
            twitch: twitch.clone(),
            youtube,
            kick,
            pressed_row: Rc::default(),
            detached: false,
            tab: 0,
            target: SendTarget::All,
            message,
            title,
            category,
            tags,
            search,
            language: "es".into(),
            category_pick: None,
            results: Vec::new(),
            searching: false,
            search_seq: 0,
            loaded_revision: 0,
            form_error: None,
            viewers: Vec::new(),
            suggestion_ix: 0,
            suggestions_dismissed: false,
            placeholders_english: crate::i18n::is_english(),
            #[cfg(test)]
            renders: 0,
            _subs,
        };
        this.sync_form(&twitch, window, cx);
        this
    }

    /// El contenido de la ventana del chat.
    pub fn detached(main: Entity<MainView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::new(main, window, cx);
        this.detached = true;
        this.viewers = this.main.read(cx).viewers_shown(cx);
        this
    }

    /// Por cuánto se multiplican los tamaños de este chat.
    fn scale(&self, cx: &App) -> f32 {
        let ui = &self.main.read(cx).config.ui;
        1. + if self.detached { ui.chat_window.zoom } else { ui.chat_zoom } as f32 * 0.1
    }

    pub fn scale_changed(&mut self, cx: &mut Context<Self>) {
        self.view.scroller.update(cx, |s, cx| s.remeasure(cx));
        cx.notify();
    }

    /// Rellena el formulario cuando llega información del canal nueva.
    fn sync_form(&mut self, twitch: &Entity<Twitch>, window: &mut Window, cx: &mut Context<Self>) {
        let t = twitch.read(cx);
        if t.channel_revision == self.loaded_revision {
            return;
        }
        self.loaded_revision = t.channel_revision;
        let Some(info) = t.channel.clone() else { return };
        self.title.update(cx, |s, cx| s.set_value(info.title.clone(), window, cx));
        self.category.update(cx, |s, cx| s.set_value(info.game_name.clone(), window, cx));
        self.tags.update(cx, |s, cx| s.set_value(info.tags.join(", "), window, cx));
        self.language = if info.broadcaster_language.is_empty() { "other".into() } else { info.broadcaster_language };
        self.category_pick =
            (!info.game_id.is_empty()).then_some(api::Category { id: info.game_id, name: info.game_name });
        self.results.clear();
        self.searching = false;
        self.form_error = None;
    }

    /// Pone los textos de ejemplo en el idioma actual si ha cambiado desde la última vez.
    fn sync_placeholders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let english = crate::i18n::is_english();
        if english == self.placeholders_english {
            return;
        }
        self.placeholders_english = english;
        let inputs = [&self.message, &self.title, &self.category, &self.tags, &self.search];
        for (input, text) in inputs.into_iter().zip(placeholders()) {
            input.update(cx, |s, cx| s.set_placeholder(text, window, cx));
        }
    }

    /// Cómo se llama el canal en cada plataforma, en minúsculas: para las menciones.
    fn channel_names(&self, cx: &App) -> Vec<String> {
        let (t, y, k) = (self.twitch.read(cx), self.youtube.read(cx), self.kick.read(cx));
        let mut names: Vec<String> = t.user.iter().flat_map(|u| [&u.login, &u.display_name])
            .chain(&t.reading)
            .chain(y.channel.as_ref().map(|c| &c.title))
            .chain(&k.reading)
            .map(|name| name.trim_start_matches('@').to_lowercase())
            .filter(|name| !name.is_empty())
            .collect();
        // En Kick la dirección lleva guiones donde el nombre lleva guiones bajos.
        names.extend(k.reading.iter().filter(|name| name.contains('-')).map(|name| name.replace('-', "_")));
        names.sort();
        names.dedup();
        names
    }

    /// Lo que se puede hacer con un mensaje, con el botón derecho.
    fn message_menu(panel: &WeakEntity<Self>, key: u64, mut menu: PopupMenu, cx: &App) -> PopupMenu {
        let Some(this) = panel.upgrade() else { return menu };
        let this = this.read(cx);
        let c = this.chat.read(cx);
        let Some(line) = c.line(key) else { return menu };
        let chat::Line::Message(message) = &line.line else { return menu };
        let item = |label: &'static str, action: fn(&mut Self, &chat::Message, u64, &mut Window, &mut Context<Self>)| {
            let (panel, message) = (panel.clone(), message.clone());
            PopupMenuItem::new(label).on_click(move |_, window, cx| {
                panel.update(cx, |this, cx| action(this, &message, key, window, cx)).ok();
            })
        };
        if !line.deleted && !message.text.trim().is_empty() {
            let label = if c.on_stream == Some(key) {
                tr("Quitar del directo", "Remove from the stream")
            } else {
                tr("Mostrar en el directo", "Show on stream")
            };
            menu = menu
                .item(item(label, |this, _, key, _, cx| this.chat.update(cx, |c, cx| c.toggle_on_stream(key, cx))))
                .item(item(tr("Copiar mensaje", "Copy message"), |_, message, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(message.text.clone()));
                }));
        }
        if message.name.is_empty() {
            return menu;
        }
        menu = menu.item(item(tr("Copiar nombre", "Copy name"), |_, message, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(message.name.trim_start_matches('@').to_string()));
        }));
        let (twitch, youtube) = this.available(cx);
        if (message.platform == Platform::Twitch && twitch) || (message.platform == Platform::YouTube && youtube) {
            menu = menu.item(item(tr("Responder", "Reply"), |this, message, _, window, cx| this.reply(message, window, cx)));
        }
        menu = menu.item(item(tr("Ver sólo sus mensajes", "Show only their messages"), |this, message, _, window, cx| {
            this.search.update(cx, |s, cx| s.set_value(message.name.clone(), window, cx));
            this.set_filter(Filter { query: message.name.to_lowercase(), platform: Some(message.platform), who: Who::Everyone }, cx);
        }));
        let own = this.twitch.read(cx).user.as_ref().is_some_and(|user| user.login == message.author);
        if message.platform == Platform::Twitch && twitch && !own && !line.deleted {
            menu = menu
                .separator()
                .item(item(tr("Borrar mensaje", "Delete message"), |this, message, _, _, cx| {
                    let command = commands::Command::Delete(message.id.clone());
                    this.twitch.update(cx, |t, cx| t.run_command(command, cx));
                }))
                .item(item(tr("Expulsar 10 minutos", "Time out for 10 minutes"), |this, message, _, _, cx| {
                    let command =
                        commands::Command::Timeout { user: message.author.clone(), seconds: 600, reason: String::new() };
                    this.twitch.update(cx, |t, cx| t.run_command(command, cx));
                }));
        }
        menu
    }

    /// Empieza una respuesta con el nombre del autor y en su plataforma.
    fn reply(&mut self, message: &chat::Message, window: &mut Window, cx: &mut Context<Self>) {
        self.target = if message.platform == Platform::Twitch { SendTarget::Twitch } else { SendTarget::YouTube };
        let text = format!("@{} ", message.name.trim_start_matches('@'));
        let end = text.encode_utf16().count() as u32;
        self.message.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            s.set_cursor_position(Position::new(0, end), window, cx);
            s.focus(window, cx);
        });
        self.tab = 0;
        cx.notify();
    }

    fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        if filter == self.view.filter {
            return;
        }
        self.view.filter = filter;
        let names = self.channel_names(cx);
        self.view.rebuild(&self.chat, &names, cx);
        cx.notify();
    }

    /// Plataformas cuyo chat se está leyendo.
    fn platforms(&self, cx: &App) -> Vec<Platform> {
        let t = self.twitch.read(cx);
        [
            (Platform::Twitch, t.user.is_some() || t.reading.is_some()),
            (Platform::YouTube, self.youtube.read(cx).channel.is_some()),
            (Platform::Kick, self.kick.read(cx).reading.is_some()),
        ]
        .into_iter()
        .filter_map(|(platform, on)| on.then_some(platform))
        .collect()
    }

    /// Búsqueda y filtros: sólo cambian lo que se ve en este panel.
    fn filter_bar(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let filter = &self.view.filter;
        let chosen = filter.platform.is_some() || filter.who != Who::Everyone;
        let tooltip = match (filter.platform, filter.who) {
            (None, Who::Everyone) => tr("Filtrar mensajes", "Filter messages").to_string(),
            (None, who) => who.label().to_string(),
            (Some(platform), Who::Everyone) => platform.label().to_string(),
            (Some(platform), who) => format!("{} · {}", platform.label(), who.label()),
        };
        let (weak, current, platforms) = (cx.entity().downgrade(), filter.clone(), self.platforms(cx));
        h_flex()
            .flex_none()
            .gap_1()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(border)
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.search)
                        .small()
                        .appearance(false)
                        .cleanable(true)
                        .prefix(super::lucide("search").small().text_color(muted)),
                ),
            )
            .child(
                Button::new("chat-filter")
                    .debug_selector(|| "chat-filter".into())
                    .ghost()
                    .small()
                    .icon(super::lucide("funnel").when(chosen, |icon| icon.text_color(palette::accent())))
                    .selected(chosen)
                    .tooltip(tooltip)
                    .dropdown_menu(move |mut menu, _, _| {
                        let item = |label: &'static str, filter: Filter| {
                            let (weak, checked) = (weak.clone(), filter == current);
                            PopupMenuItem::new(label).checked(checked).on_click(move |_, _, cx| {
                                weak.update(cx, |this, cx| this.set_filter(filter.clone(), cx)).ok();
                            })
                        };
                        if platforms.len() > 1 {
                            menu = menu.item(item(
                                tr("Todas las plataformas", "All platforms"),
                                Filter { platform: None, ..current.clone() },
                            ));
                            for platform in &platforms {
                                menu = menu.item(item(platform.label(), Filter { platform: Some(*platform), ..current.clone() }));
                            }
                            menu = menu.separator();
                        }
                        for who in Who::ALL {
                            menu = menu.item(item(who.label(), Filter { who, ..current.clone() }));
                        }
                        menu
                    }),
            )
    }

    /// (Twitch, YouTube): chats conectados a los que se puede escribir.
    fn available(&self, cx: &App) -> (bool, bool) {
        let t = self.twitch.read(cx);
        let y = self.youtube.read(cx);
        (t.user.is_some() && !t.expired, y.channel.is_some() && !y.expired)
    }

    /// (Twitch, YouTube): a dónde va el próximo mensaje según el selector.
    fn targets(&self, cx: &App) -> (bool, bool) {
        let (twitch, youtube) = self.available(cx);
        match self.target {
            SendTarget::All => (twitch, youtube),
            SendTarget::Twitch if twitch => (true, false),
            SendTarget::YouTube if youtube => (false, true),
            // El elegido ya no está conectado: se usa el que quede.
            _ => (twitch, youtube),
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.message.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        let (to_twitch, to_youtube) = self.targets(cx);
        let command = text.trim_start().starts_with('/');
        let mut sent = false;
        if to_twitch {
            sent |= self.twitch.update(cx, |t, cx| t.send_chat(&text, cx));
        } else if command {
            self.chat.update(cx, |c, cx| c.push(chat::Line::Error(tr("Los comandos sólo funcionan en el chat de Twitch", "Commands only work in the Twitch chat").into()), cx));
        }
        if to_youtube && !command {
            sent |= self.youtube.update(cx, |y, cx| y.send_message(&text, cx));
        }
        if !to_twitch && !to_youtube {
            self.chat.update(cx, |c, cx| c.push(chat::Line::Error(tr("Conecta Twitch o YouTube para escribir en el chat", "Connect Twitch or YouTube to write in the chat").into()), cx));
        }
        if sent {
            self.message.update(cx, |s, cx| s.set_value("", window, cx));
        }
    }

    fn category_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.category.read(cx).value().trim().to_string();
        if self.category_pick.as_ref().is_some_and(|c| c.name == query) {
            return;
        }
        // Al escribir, la categoría anterior deja de estar elegida.
        self.category_pick = None;
        self.search_seq += 1;
        let seq = self.search_seq;
        self.searching = !query.is_empty();
        if query.is_empty() {
            self.results.clear();
            cx.notify();
            return;
        }
        let twitch = self.twitch.clone();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let search = this
                .update(cx, |this, cx| {
                    if this.search_seq != seq {
                        return None;
                    }
                    twitch.read(cx).search_categories(query)
                })
                .ok()
                .flatten();
            let Some(search) = search else { return };
            let result = search.await;
            this.update(cx, |this, cx| {
                if this.search_seq != seq {
                    return;
                }
                this.searching = false;
                this.results = result.unwrap_or_else(|e| {
                    log::warn!("Búsqueda de categorías: {e:#}");
                    Vec::new()
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn pick(&mut self, category: api::Category, window: &mut Window, cx: &mut Context<Self>) {
        self.search_seq += 1;
        self.searching = false;
        self.results.clear();
        let name = category.name.clone();
        self.category_pick = Some(category);
        self.category.update(cx, |s, cx| s.set_value(name, window, cx));
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        match self.form_info(cx) {
            Ok(info) => {
                self.form_error = None;
                self.twitch.update(cx, |t, cx| t.save_channel(info, cx));
            }
            Err(error) => self.form_error = Some(error),
        }
        cx.notify();
    }

    fn form_info(&self, cx: &App) -> Result<api::ChannelInfo, String> {
        let title = self.title.read(cx).value().trim().to_string();
        if title.is_empty() {
            return Err(tr("El título no puede estar vacío", "The title can't be empty").into());
        }
        if title.chars().count() > 140 {
            return Err(tr("El título admite como máximo 140 caracteres", "The title can be at most 140 characters").into());
        }
        let category_text = self.category.read(cx).value().trim().to_string();
        let (game_id, game_name) = match &self.category_pick {
            Some(c) => (c.id.clone(), c.name.clone()),
            None if category_text.is_empty() => (String::new(), String::new()),
            None => return Err(tr("Elige la categoría de la lista de resultados", "Choose the category from the results list").into()),
        };
        let tags = api::parse_tags(&self.tags.read(cx).value())?;
        Ok(api::ChannelInfo { title, game_id, game_name, broadcaster_language: self.language.clone(), tags })
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.main.update(cx, |m, cx| {
            m.config.ui.twitch_panel = false;
            m.settings_changed(cx);
        });
    }
}

impl LivePanel {
    /// Avisos de estado de cada chat (conectando, desconectado, sesión caducada…).
    fn chat_statuses(&self, cx: &App) -> Vec<(Platform, String, Hsla)> {
        let muted = cx.theme().muted_foreground;
        let mut statuses = Vec::new();
        let t = self.twitch.read(cx);
        if t.user.is_some() || t.reading.is_some() {
            match &t.chat_status {
                _ if t.expired => statuses.push((Platform::Twitch, session_expired().into(), palette::warn())),
                ChatStatus::Connected => {}
                ChatStatus::Connecting => {
                    statuses.push((Platform::Twitch, tr("Conectando al chat…", "Connecting to chat…").into(), muted))
                }
                ChatStatus::Disconnected(error) => statuses.push((
                    Platform::Twitch,
                    trf!("Chat desconectado, reintentando… ({error})", "Chat disconnected, retrying… ({error})"),
                    palette::warn(),
                )),
            }
        }
        let y = self.youtube.read(cx);
        if y.channel.is_some() {
            match &y.status {
                _ if y.expired => statuses.push((Platform::YouTube, session_expired().into(), palette::warn())),
                YtStatus::Live { .. } | YtStatus::Waiting => {}
                YtStatus::Error(error) => statuses.push((Platform::YouTube, error.clone(), palette::warn())),
            }
        }
        let k = self.kick.read(cx);
        if k.reading.is_some() {
            match &k.status {
                KickStatus::Connected => {}
                KickStatus::Connecting => {
                    statuses.push((Platform::Kick, tr("Conectando al chat…", "Connecting to chat…").into(), muted))
                }
                KickStatus::Error(error) => statuses.push((
                    Platform::Kick,
                    trf!("Chat desconectado, reintentando… ({error})", "Chat disconnected, retrying… ({error})"),
                    palette::warn(),
                )),
            }
        }
        statuses
    }

    /// Logo de cada plataforma conectada, con su estado y sus espectadores.
    pub fn platform_dots(&self, cx: &App) -> Vec<Div> {
        let theme = cx.theme();
        let (twitch_on, youtube_on) = (self.twitch.read(cx).user.is_some(), self.youtube.read(cx).channel.is_some());
        let reading = self.twitch.read(cx).reading.is_some();
        let dot = |ok: bool, expired: bool| if expired { palette::warn() } else if ok { palette::ok() } else { theme.muted_foreground };
        let t = self.twitch.read(cx);
        let twitch_dot = dot(t.chat_status == ChatStatus::Connected, t.expired);
        let y = self.youtube.read(cx);
        let youtube_dot = dot(y.is_live(), y.expired);
        let k = self.kick.read(cx);
        let kick_dot = k.reading.is_some().then(|| match k.status {
            KickStatus::Connected => palette::ok(),
            KickStatus::Connecting => theme.muted_foreground,
            KickStatus::Error(_) => palette::warn(),
        });
        let platform = |platform: Platform, color: Hsla| {
            h_flex()
                .gap_1()
                .child(super::platform_logo_sized(platform, 16., theme.muted_foreground))
                .child(div().size(px(6.)).rounded_full().bg(color))
                .when_some(self.viewers.iter().find(|(p, _)| *p == platform), |el, (_, count)| {
                    el.child(div().text_xs().text_color(theme.muted_foreground).child(super::viewers::short(*count)))
                })
        };
        let mut dots = Vec::new();
        if twitch_on || reading {
            dots.push(platform(Platform::Twitch, twitch_dot));
        }
        if youtube_on {
            dots.push(platform(Platform::YouTube, youtube_dot));
        }
        dots.extend(kick_dot.map(|color| platform(Platform::Kick, color)));
        dots
    }

    fn chat_tab(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme().clone();
        let statuses = self.chat_statuses(cx);
        let c = self.chat.read(cx);
        let empty = c.lines().is_empty();
        let filtered_out = !empty && self.view.is_empty();
        let scale = self.scale(cx);
        // Los avisos del moderador cuya línea no se ve entera se fijan encima del chat. Se decide
        // al colocar la lista, en el mismo frame: `alert_rows` apunta dónde ha quedado cada línea.
        let alert_rows: Rc<RefCell<HashMap<u64, Bounds<Pixels>>>> = Rc::default();
        let alerts: Vec<(u64, AnyElement)> = c
            .alerts()
            .iter()
            .map(|(key, message)| (*key, chat::pinned_alert(c, scale, *key, message, self.chat.downgrade(), cx)))
            .collect();
        let rows = alert_rows.clone();
        let scroller_state = self.view.scroller.clone();
        let (twitch_ok, youtube_ok) = self.available(cx);
        let writable = (twitch_ok && self.twitch.read(cx).chat_status == ChatStatus::Connected)
            || (youtube_ok && self.youtube.read(cx).is_live());
        // El menú es de la lista y no de cada fila: con el chat en movimiento, la fila
        // pulsada se va de debajo del ratón y su menú se cerraría solo.
        let pressed_row = self.pressed_row.clone();
        let pressed = self.pressed_row.clone();
        let menu_panel = cx.weak_entity();
        let (panel, weak_chat, weak_twitch) = (cx.weak_entity(), self.chat.downgrade(), self.twitch.downgrade());
        let scroller = MessageScroller::new("live-chat", scroller_state, move |ix, _, cx| {
            let (Some(panel), Some(chat), Some(twitch)) = (panel.upgrade(), weak_chat.upgrade(), weak_twitch.upgrade()) else {
                return div().into_any_element();
            };
            let c = chat.read(cx);
            let Some(line) = panel.read(cx).view.line(ix, c) else { return div().into_any_element() };
            let row = chat::chat_line(c, scale, line, twitch.read(cx), chat.downgrade(), cx);
            let key = line.key;
            let row = match &line.line {
                chat::Line::Message(_) => {
                    let pressed = pressed_row.clone();
                    div()
                        .capture_any_mouse_down(move |_, _, _| pressed.set(Some(key)))
                        .child(row)
                        .into_any_element()
                }
                _ => row,
            };
            if !c.alerts().iter().any(|(alert, _)| *alert == key) {
                return row;
            }
            let rows = rows.clone();
            let note_bounds = canvas(move |bounds, _, _| _ = rows.borrow_mut().insert(key, bounds), |_, _, _, _| {});
            div().relative().child(row).child(note_bounds.absolute().top_0().left_0().size_full()).into_any_element()
        })
        .with_jump_button_label(tr("Ir a lo último", "Jump to latest"))
        .with_row_style(StyleRefinement::default().px_2().pb(px(2.)))
        .size_full();
        let has_account = self.twitch.read(cx).user.is_some() || self.youtube.read(cx).channel.is_some();
        let send = Button::new("chat-send")
            .primary()
            .icon(AppIcon::Send.icon())
            .tooltip(tr("Enviar (Intro)", "Send (Return)"))
            .disabled(!writable)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx)));
        v_flex()
            .flex_1()
            .min_h_0()
            .child(self.filter_bar(cx))
            .children(statuses.into_iter().map(|(platform, text, color)| {
                h_flex()
                    .flex_none()
                    .gap_1p5()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(color)
                    .child(super::platform_logo_sized(platform, 12., theme.muted_foreground))
                    .child(div().flex_1().min_w_0().truncate().child(text))
            }))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    // Si el panel es muy bajo, el aviso de chat vacío no se sale por debajo.
                    .overflow_hidden()
                    .debug_selector(|| "chat-messages".into())
                    .child(
                        div()
                            .id("chat-list")
                            .size_full()
                            .capture_any_mouse_down({
                                let pressed = pressed.clone();
                                move |_, _, _| pressed.set(None)
                            })
                            .child(scroller)
                            .context_menu(move |menu, _, cx| match pressed.get() {
                                Some(key) => Self::message_menu(&menu_panel, key, menu, cx),
                                None => menu,
                            }),
                    )
                    .when(empty, |el| {
                        el.child(
                            // Sin `top_0`/`left_0` el bloque absoluto queda en su posición
                            // estática, debajo del scroller: fuera del panel, encima del dock.
                            v_flex()
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full()
                                .debug_selector(|| "chat-empty".into())
                                .items_center()
                                .justify_center()
                                .gap_1()
                                .text_color(theme.muted_foreground)
                                .child(AppIcon::MessageSquare.icon().with_size(px(24.)))
                                .child(div().text_sm().child(tr("Bienvenido al chat", "Welcome to the chat")))
                                .child(
                                    div()
                                        .text_xs()
                                        .child(tr(
                                            "El icono junto a cada mensaje lo muestra en el directo",
                                            "The icon next to each message shows it on stream",
                                        )),
                                ),
                        )
                    })
                    .when(filtered_out, |el| {
                        el.child(
                            v_flex()
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(tr("Ningún mensaje coincide con el filtro", "No messages match the filter"))
                                .child(
                                    Button::new("chat-filter-clear")
                                        .debug_selector(|| "chat-filter-clear".into())
                                        .outline()
                                        .small()
                                        .label(tr("Quitar filtros", "Clear filters"))
                                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                            this.search.update(cx, |s, cx| s.set_value("", window, cx));
                                            this.set_filter(Filter::default(), cx);
                                        })),
                                ),
                        )
                    })
                    .child(
                        canvas(
                            move |area, window, cx| {
                                let rows = alert_rows.borrow();
                                let mut top = area.top();
                                let mut pinned = Vec::new();
                                for (key, mut alert) in alerts {
                                    let seen = |row: &Bounds<Pixels>| row.top() >= top - px(1.) && row.bottom() <= area.bottom() + px(1.);
                                    if rows.get(&key).is_some_and(seen) {
                                        continue;
                                    }
                                    let space = size(AvailableSpace::Definite(area.size.width), AvailableSpace::MinContent);
                                    let height = alert.layout_as_root(space, window, cx).height;
                                    alert.prepaint_at(point(area.left(), top), window, cx);
                                    top += height;
                                    pinned.push(alert);
                                }
                                pinned
                            },
                            |_, pinned, window, cx| {
                                for mut alert in pinned {
                                    alert.paint(window, cx);
                                }
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    ),
            )
            .when(!has_account, |el| {
                el.child(
                    div()
                        .flex_none()
                        .px_3()
                        .py_2()
                        .border_t_1()
                        .border_color(theme.border)
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(tr(
                            "Sólo lectura. Conecta tu cuenta en Ajustes → Emisión para escribir y cambiar el título.",
                            "Read-only. Connect your account in Settings → Stream to write and to change the title.",
                        )),
                )
            })
            .when(has_account, |el| el.child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .p_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .relative()
                    .when_some(self.target_selector(cx), |el, selector| el.child(selector))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| this.move_suggestion(-1, cx)))
                            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| this.move_suggestion(1, cx)))
                            .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                                if let Some(command) = this.selected_suggestion(cx) {
                                    this.complete(command, window, cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                                if !this.suggestions(cx).is_empty() {
                                    this.suggestions_dismissed = true;
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }))
                            .child(Input::new(&self.message).disabled(!writable)),
                    )
                    .child(send)
                    .when_some(self.command_popup(cx), |el, popup| el.child(popup)),
            ))
    }

    /// Selector de destino del mensaje, sólo con Twitch y YouTube conectados a la vez.
    fn target_selector(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (twitch, youtube) = self.available(cx);
        if !(twitch && youtube) {
            return None;
        }
        let muted = cx.theme().muted_foreground;
        let logos = h_flex()
            .gap_0p5()
            .when(self.target != SendTarget::YouTube, |el| el.child(super::platform_logo_sized(Platform::Twitch, 14., muted)))
            .when(self.target != SendTarget::Twitch, |el| el.child(super::platform_logo_sized(Platform::YouTube, 14., muted)));
        let weak = cx.entity().downgrade();
        let current = self.target;
        Some(
            Button::new("chat-target")
                .ghost()
                .small()
                .child(logos)
                .tooltip(trf!("Enviar a: {}", "Send to: {}", current.label()))
                .dropdown_menu(move |mut menu, _, _| {
                    for target in [SendTarget::All, SendTarget::Twitch, SendTarget::YouTube] {
                        let weak = weak.clone();
                        menu = menu.item(PopupMenuItem::new(target.label()).checked(target == current).on_click(move |_, _, cx| {
                            weak.update(cx, |this, cx| {
                                this.target = target;
                                cx.notify();
                            })
                            .ok();
                        }));
                    }
                    menu
                })
                .into_any_element(),
        )
    }

    /// Comandos que encajan con lo escrito (vacío si no se está escribiendo uno).
    fn suggestions(&self, cx: &App) -> Vec<&'static commands::CommandInfo> {
        if self.suggestions_dismissed {
            return Vec::new();
        }
        commands::suggestions(&self.message.read(cx).value())
    }

    fn selected_suggestion(&self, cx: &App) -> Option<&'static commands::CommandInfo> {
        let suggestions = self.suggestions(cx);
        suggestions.get(self.suggestion_ix.min(suggestions.len().saturating_sub(1))).copied()
    }

    fn move_suggestion(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.suggestions(cx).len();
        if count == 0 {
            return;
        }
        let ix = self.suggestion_ix.min(count - 1) as isize + delta;
        self.suggestion_ix = ix.rem_euclid(count as isize) as usize;
        cx.stop_propagation();
        cx.notify();
    }

    /// Escribe «/comando » en el campo, con el cursor al final.
    fn complete(&mut self, command: &commands::CommandInfo, window: &mut Window, cx: &mut Context<Self>) {
        let text = format!("/{} ", command.name);
        let end = text.len() as u32;
        self.message.update(cx, |s, cx| {
            s.set_value(text, window, cx);
            s.set_cursor_position(Position::new(0, end), window, cx);
        });
        self.suggestion_ix = 0;
        cx.notify();
    }

    /// Intro: si hay sugerencias, completa el comando; si ya está completo y
    /// no necesita argumentos, lo ejecuta.
    fn on_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(command) = self.selected_suggestion(cx) {
            let typed = self.message.read(cx).value().trim().to_lowercase();
            let exact = typed == format!("/{}", command.name);
            if !exact || command.args.starts_with('<') {
                self.complete(command, window, cx);
                return;
            }
        }
        self.send(window, cx);
    }

    /// Lista de comandos sobre el campo de mensaje, o la ayuda del comando que se está escribiendo.
    fn command_popup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme().clone();
        let suggestions = self.suggestions(cx);
        let popup = || {
            v_flex()
                .absolute()
                .bottom_full()
                .left_2()
                .right_2()
                .mb_1()
                .p_1()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow_lg()
        };
        if suggestions.is_empty() {
            // Ya escrito el comando: recuerda sus argumentos.
            let text = self.message.read(cx).value();
            let name = text.strip_prefix('/')?.split_whitespace().next()?.to_lowercase();
            let command = commands::COMMANDS.iter().find(|c| c.name == name && !c.args.is_empty())?;
            return Some(
                popup()
                    .px_2()
                    .child(
                        h_flex()
                            .gap_1()
                            .text_xs()
                            .child(div().font_semibold().child(format!("/{}", command.name)))
                            .child(div().text_color(theme.muted_foreground).child(command.args)),
                    )
                    .into_any_element(),
            );
        }
        // Ventana de 8 sugerencias que contiene la seleccionada.
        const VISIBLE: usize = 8;
        let selected = self.suggestion_ix.min(suggestions.len() - 1);
        let first = selected.saturating_sub(VISIBLE - 1);
        let rows = suggestions.iter().enumerate().skip(first).take(VISIBLE).map(|(ix, command)| {
            let command: &'static commands::CommandInfo = command;
            let soft = if ix == selected { palette::on_selected_muted() } else { theme.muted_foreground };
            v_flex()
                .id(("twitch-command", ix))
                .px_2()
                .py_1()
                .rounded(theme.radius)
                .cursor_pointer()
                .map(|el| {
                    if ix == selected {
                        el.bg(palette::row_selected()).text_color(palette::on_selected())
                    } else {
                        el.hover(|s| s.bg(palette::row_hover()))
                    }
                })
                .child(
                    h_flex()
                        .gap_1()
                        .text_sm()
                        .child(div().font_semibold().child(format!("/{}", command.name)))
                        .child(div().text_xs().text_color(soft).child(command.args)),
                )
                .child(div().text_xs().text_color(soft).child(command.help))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.complete(command, window, cx);
                    this.message.update(cx, |s, cx| s.focus(window, cx));
                }))
        });
        Some(
            popup()
                .children(rows)
                .child(
                    div()
                        .px_2()
                        .pt_1()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(tr(
                            "↑↓ elegir · Tab o Intro completar · Esc cerrar",
                            "↑↓ select · Tab or Return complete · Esc close",
                        )),
                )
                .into_any_element(),
        )
    }

    fn info_tab(&self, cx: &mut Context<Self>) -> Div {
        let t = self.twitch.read(cx);
        let busy = t.channel_busy;
        let error = self.form_error.clone().or_else(|| t.channel_error.clone());
        let loaded = t.channel.is_some();
        let notification_url = t.user.as_ref().map(|u| u.edit_stream_info_url());
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let label = |text: &'static str| div().text_xs().font_semibold().text_color(muted).child(text);
        let title_len = self.title.read(cx).value().chars().count();

        let mut languages: Vec<(SharedString, String)> =
            languages().iter().map(|(code, name)| ((*name).into(), code.to_string())).collect();
        if !languages.iter().any(|(_, code)| *code == self.language) {
            languages.push((self.language.to_uppercase().into(), self.language.clone()));
        }
        let weak = cx.entity().downgrade();
        let language = super::dropdown("twitch-language", languages, self.language.clone(), false, move |code, _, cx| {
            weak.update(cx, |this, cx| {
                this.language = code;
                cx.notify();
            })
            .ok();
        });

        let results = self.results.iter().enumerate().map(|(ix, category)| {
            let category = category.clone();
            div()
                .id(("twitch-category", ix))
                .px_2()
                .py_1p5()
                .rounded(theme.radius)
                .text_sm()
                .cursor_pointer()
                .hover(|s| s.bg(palette::row_hover()))
                .child(category.name.clone())
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick(category.clone(), window, cx)))
        });
        let no_results = !self.searching && self.results.is_empty() && self.category_pick.is_none() && {
            !self.category.read(cx).value().trim().is_empty()
        };
        let body = v_flex()
            .gap_4()
            .p_3()
            .child(
                v_flex()
                    .gap_1p5()
                    .child(h_flex().justify_between().child(label(tr("TÍTULO", "TITLE"))).child(
                        div().text_xs().text_color(if title_len > 140 { palette::live() } else { muted }).child(format!("{title_len}/140")),
                    ))
                    .child(Input::new(&self.title).small()),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(label(tr("CATEGORÍA", "CATEGORY")))
                    .child(Input::new(&self.category).small().prefix(lucide("search").small().text_color(muted)))
                    .when(self.searching, |el| el.child(div().text_xs().text_color(muted).child(tr("Buscando…", "Searching…"))))
                    .when(no_results, |el| el.child(div().text_xs().text_color(muted).child(tr("Sin resultados", "No results"))))
                    .when(!self.results.is_empty(), |el| {
                        el.child(
                            v_flex()
                                .p_1()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.popover)
                                .children(results),
                        )
                    }),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(label(tr("ETIQUETAS", "TAGS")))
                    .child(Input::new(&self.tags).small())
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(tr(
                                "Separadas por comas. Hasta 10, sólo letras y números (máx. 25 caracteres).",
                                "Comma-separated. Up to 10, letters and numbers only (max. 25 characters).",
                            )),
                    ),
            )
            .child(v_flex().gap_1p5().child(label(tr("IDIOMA", "LANGUAGE"))).child(h_flex().child(language)))
            .when_some(notification_url, |el, url| {
                el.child(
                    v_flex()
                        .gap_1p5()
                        .child(label(tr("NOTIFICACIÓN DE DIRECTO", "GO LIVE NOTIFICATION")))
                        .child(div().text_xs().text_color(muted).child(tr(
                            "Twitch no deja cambiarla desde aplicaciones externas: se edita en su panel, junto al resto de la información.",
                            "Twitch doesn't let external apps change it: edit it in its dashboard, along with the rest of the info.",
                        )))
                        .child(
                            h_flex().child(
                                Button::new("twitch-notification")
                                    .white()
                                    .small()
                                    .icon(lucide("external-link"))
                                    .label(tr("Editar en Twitch", "Edit on Twitch"))
                                    .on_click(move |_, _, cx| cx.open_url(&url)),
                            ),
                        ),
                )
            })
            .when_some(error, |el, error| {
                el.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded(theme.radius)
                        .bg(palette::live().opacity(0.12))
                        .text_color(palette::live())
                        .text_xs()
                        .child(error),
                )
            });
        v_flex()
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_h_0().child(v_flex().size_full().overflow_y_scrollbar().child(body)))
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .p_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        Button::new("twitch-reload")
                            .ghost()
                            .small()
                            .icon(lucide("refresh-cw"))
                            .tooltip(tr("Volver a cargar desde Twitch", "Reload from Twitch"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.twitch.update(cx, |t, cx| t.load_channel(cx));
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("twitch-save")
                            .primary()
                            .small()
                            .label(tr("Actualizar", "Update"))
                            .loading(busy)
                            .disabled(busy || !loaded)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.save(cx))),
                    ),
            )
    }
}

impl Render for LivePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.renders += 1;
        }
        self.sync_placeholders(window, cx);
        let theme = cx.theme().clone();
        let chat_left = self.main.read(cx).config.ui.chat_left;
        let twitch_on = self.twitch.read(cx).user.is_some();
        let header = h_flex()
            .flex_none()
            .h(px(36.))
            .pl_3()
            .pr_1()
            .gap_3()
            .border_b_1()
            .border_color(theme.border)
            .child(div().flex_1().min_w_0().text_sm().font_semibold().child("Chat"))
            .children(self.platform_dots(cx))
            .child(
                Button::new("chat-panel-detach")
                    .debug_selector(|| "chat-panel-detach".into())
                    .ghost()
                    .xsmall()
                    .icon(super::lucide("square-arrow-out-up-right"))
                    .tooltip(tr("Sacar el chat a otra ventana", "Move the chat to its own window"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.main.update(cx, |m, cx| m.open_chat_window(cx));
                    })),
            )
            .child(
                Button::new("chat-panel-move")
                    .debug_selector(|| "chat-panel-move".into())
                    .ghost()
                    .xsmall()
                    .icon(super::lucide(if chat_left { "panel-right" } else { "panel-left" }))
                    .tooltip(if chat_left {
                        tr("Mover el chat a la derecha", "Move the chat to the right")
                    } else {
                        tr("Mover el chat a la izquierda", "Move the chat to the left")
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.main.update(cx, |m, cx| m.move_chat_panel(cx));
                        cx.notify();
                    })),
            )
            .child(
                Button::new("chat-panel-close")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip(tr("Ocultar el panel", "Hide the panel"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close(cx))),
            );
        // La información del stream es de Twitch: sin Twitch sólo queda el chat.
        if !twitch_on {
            self.tab = 0;
        }
        let labels = if twitch_on { vec!["Chat", tr("Información del stream", "Stream info")] } else { vec!["Chat"] };
        let tabs = TabBar::new("chat-panel-tabs")
            .underline()
            .small()
            .px_2()
            .selected_index(self.tab)
            .children(labels.iter().map(|label| Tab::new().label(*label)))
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.tab = *ix;
                cx.notify();
            }));
        let body = if self.tab == 0 { self.chat_tab(cx) } else { self.info_tab(cx) };
        v_flex()
            .min_h_0()
            .bg(palette::panel())
            .border_color(cx.theme().border)
            .map(|el| {
                if self.detached {
                    // La ventana ya tiene su cabecera; con una sola pestaña, sobra la barra.
                    return el.w_full().flex_1().when(twitch_on, |el| el.child(div().flex_none().child(tabs)));
                }
                el.w(px(PANEL_WIDTH))
                    .flex_none()
                    .h_full()
                    .map(|el| if chat_left { el.border_r_1() } else { el.border_l_1() })
                    .child(header)
                    .child(div().flex_none().child(tabs))
            })
            .child(body)
    }
}

#[cfg(test)]
impl LivePanel {
    pub fn set_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` también exporta un `test`: el atributo que genera `gpui_kit::test` debe ser el de Rust.
    use crate::config::{Config, SourceKind, TwitchAccount, YouTubeAccount};
    use crate::ui::chat::Line;
    use crate::ui::settings;
    use crate::ui::test_support::{drawer, frame, open_shell, test_config};
    use core::prelude::v1::test;
    use gpui_kit::component::WindowExt as _;

    fn config_with_accounts() -> Config {
        let mut config = test_config("chat-test");
        config.ui.twitch_panel = true;
        config.twitch = Some(TwitchAccount {
            user_id: "1".into(),
            login: "midudev".into(),
            display_name: "midudev".into(),
            access_token: "a".into(),
            refresh_token: "r".into(),
        });
        config.youtube = Some(YouTubeAccount {
            channel_id: "UC1".into(),
            title: "midudev".into(),
            access_token: "a".into(),
            refresh_token: "r".into(),
        });
        config
    }

    /// El panel está cacheado: los frames del preview (30-60 por segundo) no lo
    /// reconstruyen, pero un mensaje nuevo sí se ve.
    #[gpui_kit::test]
    fn chat_panel_is_rebuilt_only_when_it_changes(cx: &mut TestAppContext) {
        let (handle, shell) = open_shell(cx, config_with_accounts(), None);
        let draw = drawer(handle);
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        draw(cx);
        let (main, panel) = shell.read_with(cx, |s, _| (s.main().clone(), s.chat_panel().cloned()));
        let panel = panel.expect("el panel se muestra con una cuenta conectada");
        let chat = main.read_with(cx, |m, _| m.chat.clone());
        let renders = |cx: &mut TestAppContext| panel.read_with(cx, |p, _| p.renders);
        let start = renders(cx);
        for _ in 0..3 {
            shell.update(cx, |s, cx| s.notify_preview(cx));
            draw(cx);
        }
        assert_eq!(renders(cx), start, "los frames del preview no reconstruyen el chat");
        chat.update(cx, |c, cx| c.push(chat::Line::Notice("Hola desde el test".into()), cx));
        draw(cx);
        assert_eq!(renders(cx), start + 1, "un mensaje nuevo repinta el chat");
        main.update(cx, |m, _| m.engine.shutdown());
    }

    #[gpui_kit::test]
    #[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
    fn empty_chat_notice_stays_inside_the_panel(cx: &mut TestAppContext) {
        let (handle, shell) = open_shell(cx, config_with_accounts(), Some(size(px(1320.), px(860.))));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let main = shell.read_with(cx, |s, _| s.main().clone());
        let mut cx = VisualTestContext::from_window(handle, cx);
        let area = cx.debug_bounds("chat-messages").expect("zona de mensajes del chat");
        let notice = cx.debug_bounds("chat-empty").expect("aviso de chat vacío");
        // Antes quedaba justo debajo de la zona de mensajes, pintado encima del dock.
        assert_eq!(notice, area, "el aviso ocupa la zona de mensajes: {notice:?} vs {area:?}");
        main.update(&mut cx, |m, _| m.engine.shutdown());
    }

    #[gpui_kit::test]
    #[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
    fn the_chat_can_go_on_either_side(cx: &mut TestAppContext) {
        let (handle, shell) = open_shell(cx, config_with_accounts(), None);
        let main = shell.read_with(cx, |s, _| s.main().clone());
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let mut cx = VisualTestContext::from_window(handle, cx);
        let width = cx.update(|window, _| window.viewport_size().width);
        let right = cx.debug_bounds("chat-messages").expect("chat a la derecha");
        assert_eq!(right.right(), width, "por defecto, pegado a la derecha");
        let button = cx.debug_bounds("chat-panel-move").expect("botón de mover");
        cx.simulate_click(button.center(), Modifiers::default());
        let left = cx.debug_bounds("chat-messages").expect("chat a la izquierda");
        assert_eq!((left.left(), left.size.width), (px(0.), right.size.width));
        main.update(&mut cx, |m, _| {
            assert!(m.config.ui.chat_left);
            m.engine.shutdown();
        });
    }

    /// Los mensajes de Kick entran en el mismo chat; los filtros sólo cambian lo que se ve aquí.
    #[gpui_kit::test]
    #[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
    fn kick_joins_the_chat_and_filters_only_change_the_panel(cx: &mut TestAppContext) {
        use crate::kick::chat::{Event, Message, Role, Status};
        let mut config = test_config("kick-chat");
        config.ui.twitch_panel = true;
        config.kick_chat_channel = "canal".into();
        config.scenes[0].sources.push(crate::config::Source::new("Chat", SourceKind::ChatFeed(Default::default()), (1920, 1080)));
        let (handle, shell) = open_shell(cx, config, None);
        let (main, panel) = shell.read_with(cx, |s, _| (s.main().clone(), s.chat_panel().cloned()));
        let panel = panel.expect("con un canal de Kick basta para tener chat");
        let (kick, chat) = main.read_with(cx, |m, _| (m.kick.clone(), m.chat.clone()));
        assert_eq!(kick.read_with(cx, |k, _| k.reading.clone()), Some("canal".into()));
        let message = |id: &str, name: &str, text: &str, roles: Vec<Role>| {
            Event::Message(Message {
                id: id.into(), slug: name.into(), name: name.into(), color: None, text: text.into(), roles, emotes: Vec::new(),
            })
        };
        kick.update(cx, |k, cx| {
            k.on_events([
                Event::Status(Status::Connected),
                message("1", "ana", "hola @canal", vec![]),
                message("2", "mod", "bienvenidos", vec![Role::Moderator]),
                message("3", "troll", "spam", vec![]),
                Event::Ban("troll".into()),
            ], cx);
        });
        let shown = |cx: &mut TestAppContext| panel.read_with(cx, |p, _| p.view.len());
        let feed = |cx: &mut TestAppContext| main.read_with(cx, |m, _| m.engine.chat_messages().len());
        assert_eq!((shown(cx), feed(cx)), (3, 2), "el expulsado se ve tachado, pero no sale en el directo");
        assert!(chat.read_with(cx, |c, _| c.lines()[2].deleted));

        panel.update(cx, |p, cx| p.set_filter(Filter { who: Who::Mentions, ..Default::default() }, cx));
        assert_eq!((shown(cx), feed(cx)), (1, 2));
        kick.update(cx, |k, cx| k.on_events([message("4", "eva", "nada", vec![]), message("5", "eva", "¿@Canal?", vec![])], cx));
        cx.run_until_parked();
        assert_eq!((shown(cx), feed(cx)), (2, 4), "lo nuevo también se filtra");

        // El menú de un mensaje sigue abierto aunque lleguen otros.
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        {
            let mut cx = VisualTestContext::from_window(handle, cx);
            let area = cx.debug_bounds("chat-messages").unwrap();
            let at = area.origin + point(px(60.), px(12.));
            cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
            cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
            assert!(panel.read_with(&cx, |p, _| p.pressed_row.get().is_some()), "pulsado sobre un mensaje");
            let empty = area.center();
            cx.simulate_mouse_down(empty, MouseButton::Right, Modifiers::default());
            cx.simulate_mouse_up(empty, MouseButton::Right, Modifiers::default());
            assert!(panel.read_with(&cx, |p, _| p.pressed_row.get().is_none()), "fuera de los mensajes no hay menú");
        }

        // Sin resultados, un botón quita los filtros.
        panel.update(cx, |p, cx| p.set_filter(Filter { query: "zzz".into(), ..Default::default() }, cx));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let mut cx = VisualTestContext::from_window(handle, cx);
        let clear = cx.debug_bounds("chat-filter-clear").expect("botón de quitar filtros");
        cx.simulate_click(clear.center(), Modifiers::default());
        assert_eq!(panel.read_with(&cx, |p, _| p.view.len()), 5);
        assert!(cx.debug_bounds("chat-filter-clear").is_none());

        // Sus espectadores salen en la barra superior y junto a su logo, y un cambio repinta el panel.
        assert!(cx.debug_bounds("viewers").is_none(), "sin datos no se enseña nada");
        main.update(&mut cx, |m, cx| m.set_viewers(Platform::Kick, Some(1234), cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("viewers").is_some());
        assert_eq!(panel.read_with(&cx, |p, _| p.viewers.clone()), [(Platform::Kick, Some(1234))]);

        // Quitar el canal quita sus mensajes.
        kick.update(&mut cx, |k, cx| k.read_channel("", cx));
        cx.run_until_parked();
        assert!(panel.read_with(&cx, |p, _| p.view.is_empty()));
        main.update(&mut cx, |m, _| m.engine.shutdown());
    }

    #[gpui_kit::test]
    fn only_the_icon_of_a_message_toggles_it_on_stream(cx: &mut TestAppContext) {
        let (handle, shell) = open_shell(cx, config_with_accounts(), None);
        let main = shell.read_with(cx, |s, _| s.main().clone());
        let (twitch, chat) = main.read_with(cx, |m, _| (m.twitch.clone(), m.chat.clone()));
        twitch.update(cx, |t, cx| t.fake_session(cx));
        let key = chat.read_with(cx, |c, _| c.lines()[1].key);
        chat.update(cx, |c, cx| c.toggle_on_stream(key, cx));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let mut cx = VisualTestContext::from_window(handle, cx);
        let line = cx.debug_bounds("chat-line-on-stream").expect("línea en el directo");
        let icon = cx.debug_bounds("chat-on-stream-icon").expect("icono de la línea");
        assert_eq!(icon.size.height, line.size.height, "la caja del icono ocupa la altura de la línea");
        assert!(icon.right() <= line.right() && icon.top() >= line.top(), "{icon:?} dentro de {line:?}");
        // Sólo el icono lo quita o lo pone: el logo y el texto no hacen nada.
        let y = line.center().y;
        let icon_x = icon.center().x;
        for (x, shown) in [(line.left() + px(6.), true), (line.center().x, true), (icon_x, false), (icon_x, true), (icon_x, false)] {
            cx.simulate_click(point(x, y), Modifiers::default());
            assert_eq!(chat.read_with(&cx, |c, _| c.on_stream == Some(key)), shown, "clic en x = {x:?}");
        }
        // Con tiempo en su fuente se quita solo; el de ejemplo, al ir a emitir.
        main.update(&mut cx, |m, cx| {
            for source in &mut m.config.scenes[0].sources {
                if let SourceKind::Chat(style) = &mut source.kind {
                    style.hide_secs = 5;
                }
            }
            m.scene_changed(cx);
        });
        let on_stream = |cx: &VisualTestContext| chat.read_with(cx, |c, _| c.on_stream);
        chat.update(&mut cx, |c, cx| c.toggle_on_stream(key, cx));
        cx.executor().advance_clock(Duration::from_secs(4));
        cx.run_until_parked();
        assert_eq!(on_stream(&cx), Some(key));
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        assert_eq!(on_stream(&cx), None);
        assert!(main.read_with(&cx, |m, _| m.chat_highlight.is_none()));
        chat.update(&mut cx, |c, cx| c.show_sample(cx));
        assert!(main.read_with(&cx, |m, _| m.chat_highlight.is_some()));
        main.update(&mut cx, |m, cx| m.hide_chat_sample(cx));
        cx.run_until_parked();
        assert_eq!(on_stream(&cx), None);
        assert!(main.read_with(&cx, |m, _| m.chat_highlight.is_none()));
        // Un enlace se abre sin poner el mensaje en el directo, y no se sale de la fila.
        chat.update(&mut cx, |c, cx| {
            let chat::Line::Message(message) = &c.lines()[1].line else { unreachable!() };
            let mut message = message.clone();
            message.text = format!("mira esto tan largo que se parte en varias líneas https://midu.dev/{} y fin", "a".repeat(120));
            c.push(chat::Line::Message(message), cx);
        });
        cx.run_until_parked();
        let link = cx.debug_bounds("chat-link").expect("enlace del mensaje");
        assert!(link.left() >= line.left() && link.right() <= line.right(), "{link:?} dentro de {line:?}");
        assert!(link.size.height > px(30.), "un enlace largo se parte: {link:?}");
        cx.simulate_click(link.center(), Modifiers::default());
        assert!(cx.opened_url().is_some_and(|url| url.starts_with("https://midu.dev/aaa")));
        assert!(chat.read_with(&cx, |c, _| c.on_stream.is_none()));
        main.update(&mut cx, |m, _| m.engine.shutdown());
    }

    /// Las suscripciones de Twitch salen de una en una en las fuentes «Alertas de
    /// Twitch», marcadas en el preview; sin esa fuente no se encolan.
    #[gpui_kit::test]
    #[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
    fn twitch_subscriptions_show_one_alert_at_a_time(cx: &mut TestAppContext) {
        use crate::config::{TwitchAlertEvent, TwitchAlertStyle};
        use crate::twitch::chat::{ChatEvent, ChatMessage, NoticeKind};
        let (handle, shell) = open_shell(cx, config_with_accounts(), None);
        let main = shell.read_with(cx, |s, _| s.main().clone());
        let (twitch, chat) = main.read_with(cx, |m, _| (m.twitch.clone(), m.chat.clone()));
        twitch.update(cx, |t, cx| t.fake_session(cx));
        let notice = |cx: &mut TestAppContext, login: &str, kind: NoticeKind, text: &str| {
            let message = ChatMessage {
                id: format!("{login}-{text}"),
                login: login.into(),
                display_name: login.into(),
                color: None,
                text: "¡gracias!".into(),
                action: false,
                badges: Vec::new(),
                emotes: Vec::new(),
                notice: Some((kind, text.into())),
            };
            twitch.update(cx, |t, cx| t.on_chat_event(ChatEvent::Message(message), cx));
        };
        let shown = |cx: &mut TestAppContext| chat.read_with(cx, |c, _| c.shown_twitch_alert());
        let sub = NoticeKind::Subscription { renewal: false };

        notice(cx, "ana", sub, "Suscripción");
        assert!(shown(cx).is_none(), "sin la fuente no hay alertas");

        main.update(cx, |m, cx| m.add_source("Alertas".into(), SourceKind::TwitchAlerts(TwitchAlertStyle::default()), cx));
        notice(cx, "ana", sub, "Suscripción");
        let alert = shown(cx).expect("alerta");
        assert_eq!((alert.name.as_str(), alert.title.as_str(), alert.event), ("ana", "Suscripción", TwitchAlertEvent::Subscription));
        assert_eq!(alert.text, "¡gracias!");
        assert!(!alert.test);
        // Las suscripciones de un regalo múltiple no avisan una a una; la renovación espera.
        notice(cx, "luis", NoticeKind::Gift { bundled: true }, "Regala una suscripción a Ana");
        notice(cx, "eva", NoticeKind::Subscription { renewal: true }, "Suscripción · 3 meses");
        notice(cx, "raider", NoticeKind::Raid, "Raid con 10 espectadores");
        assert_eq!(chat.read_with(cx, |c, _| c.queued_twitch_alerts()), 1);
        assert_eq!(shown(cx).unwrap().name, "ana");

        let duration = Duration::from_secs(TwitchAlertStyle::default().duration_secs.into());
        cx.executor().advance_clock(duration + Duration::from_millis(100));
        cx.run_until_parked();
        assert_eq!(shown(cx).map(|a| (a.name, a.event)), Some(("eva".into(), TwitchAlertEvent::Resubscription)));
        cx.executor().advance_clock(duration + Duration::from_millis(100));
        cx.run_until_parked();
        assert!(shown(cx).is_none(), "sin más en la cola, se quita");

        // La prueba se ve enseguida y no se emite.
        chat.update(cx, |c, cx| c.test_twitch_alert(cx));
        assert!(shown(cx).expect("prueba").test);

        // En el preview, la fuente va marcada como «Sólo Twitch».
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let mut cx = VisualTestContext::from_window(handle, cx);
        assert!(cx.debug_bounds("twitch-only").is_some());
        main.update(&mut cx, |m, _| m.engine.shutdown());
    }

    /// El aviso del moderador se fija cuando su línea deja de verse; se quita con un clic o solo.
    #[gpui_kit::test]
    #[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
    fn moderator_alerts_are_pinned_once_out_of_view(cx: &mut TestAppContext) {
        let (handle, shell) = open_shell(cx, config_with_accounts(), None);
        let main = shell.read_with(cx, |s, _| s.main().clone());
        let (twitch, chat) = main.read_with(cx, |m, _| (m.twitch.clone(), m.chat.clone()));
        twitch.update(cx, |t, cx| t.fake_session(cx));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let mut cx = VisualTestContext::from_window(handle, cx);
        let alert = |cx: &mut VisualTestContext| {
            chat.update(cx, |c, cx| {
                let Line::Message(message) = &c.lines()[0].line else { unreachable!() };
                let message = chat::Message { name: "pheralb".into(), text: "@midudev no se te oye".into(), ..message.clone() };
                c.push(Line::Message(message), cx);
            });
            cx.run_until_parked();
        };
        let fill = |cx: &mut VisualTestContext| {
            chat.update(cx, |c, cx| c.push_batch((0..80).map(|i| Line::Notice(format!("línea {i}"))), cx));
            cx.run_until_parked();
        };
        alert(&mut cx);
        assert!(cx.debug_bounds("chat-alert").is_none(), "con la línea a la vista no se fija");
        fill(&mut cx);
        let area = cx.debug_bounds("chat-messages").unwrap();
        let pinned = cx.debug_bounds("chat-alert").expect("aviso fijado");
        assert!(pinned.top() >= area.top() && pinned.bottom() < area.center().y, "{pinned:?} arriba de {area:?}");
        cx.simulate_click(pinned.center(), Modifiers::default());
        assert!(cx.debug_bounds("chat-alert").is_none(), "un clic lo descarta");

        alert(&mut cx);
        fill(&mut cx);
        assert!(cx.debug_bounds("chat-alert").is_some());
        cx.executor().advance_clock(chat::ALERT_TIME + Duration::from_secs(1));
        cx.run_until_parked();
        assert!(cx.debug_bounds("chat-alert").is_none(), "se quita solo");
        main.update(&mut cx, |m, _| m.engine.shutdown());
    }

    #[gpui_kit::test]
    #[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
    fn zooms_the_chat_and_hides_the_message_from_the_preview(cx: &mut TestAppContext) {
        let (handle, shell) = open_shell(cx, config_with_accounts(), None);
        cx.update(crate::ui::bind_keys);
        let main = shell.read_with(cx, |s, _| s.main().clone());
        let (twitch, chat) = main.read_with(cx, |m, _| (m.twitch.clone(), m.chat.clone()));
        twitch.update(cx, |t, cx| t.fake_session(cx));
        let key = chat.read_with(cx, |c, _| c.lines()[1].key);
        chat.update(cx, |c, cx| c.toggle_on_stream(key, cx));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let mut cx = VisualTestContext::from_window(handle, cx);
        let height = |cx: &mut VisualTestContext| cx.debug_bounds("chat-line-on-stream").unwrap().size.height;
        let normal = height(&mut cx);
        cx.simulate_keystrokes("ctrl-+ ctrl-= ctrl-+");
        assert!(height(&mut cx) > normal, "Ctrl++ agranda la letra");
        cx.simulate_keystrokes("ctrl-- ctrl-- ctrl--");
        assert_eq!(height(&mut cx), normal, "Ctrl+- la reduce");

        // La X de la tarjeta, cuando el motor ya la ha colocado en el lienzo.
        let start = std::time::Instant::now();
        let button = loop {
            cx.update(|window, cx| frame(window, cx));
            if let Some(bounds) = cx.debug_bounds("hide-chat") {
                break bounds;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "no aparece la X sobre el mensaje");
            std::thread::sleep(Duration::from_millis(20));
        };
        cx.simulate_click(button.center(), Modifiers::default());
        assert!(main.read_with(&cx, |m, _| m.chat_highlight.is_none() && m.selected.is_none()));
        assert!(cx.debug_bounds("hide-chat").is_none());
        main.update(&mut cx, |m, _| m.engine.shutdown());
    }

    #[gpui_kit::test]
    fn combined_chat_info_on_stream_and_settings(cx: &mut TestAppContext) {
        let mut config = config_with_accounts();
        config.scenes[0].sources.push(crate::config::Source::new(
            "Chat", crate::config::SourceKind::ChatFeed(Default::default()), (1920, 1080),
        ));
        let (handle, shell) = open_shell(cx, config, None);
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let (main, panel) = shell.read_with(cx, |s, _| (s.main().clone(), s.chat_panel().cloned()));
        let panel = panel.expect("el panel se muestra con una cuenta conectada");
        let (twitch, youtube, chat) = main.read_with(cx, |m, _| (m.twitch.clone(), m.youtube.clone(), m.chat.clone()));
        // Sin Client ID (tests) las sesiones guardadas quedan caducadas, sin red.
        assert!(twitch.read_with(cx, |t, _| t.expired && t.user.is_some()));
        assert!(youtube.read_with(cx, |y, _| y.expired && y.channel.is_some()));

        twitch.update(cx, |t, cx| t.fake_session(cx));
        youtube.update(cx, |y, cx| y.fake_session(cx));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        chat.read_with(cx, |c, _| {
            assert_eq!(c.lines().len(), 6, "4 líneas de Twitch y 2 de YouTube en el mismo chat");
            // El mensaje del usuario baneado queda marcado como eliminado.
            assert!(c.lines()[2].deleted);
            // Las fuentes «Chat» reciben los mensajes de ambos, sin los eliminados ni los avisos.
            let deleted = c.lines()[2].key;
            let feed = main.read_with(cx, |m, _| m.engine.chat_messages());
            assert!([Platform::Twitch, Platform::YouTube].iter().all(|p| feed.iter().any(|m| m.platform == *p)));
            assert!(feed.iter().all(|m| m.content.key != deleted) && feed.is_sorted_by_key(|m| m.content.key));
        });
        // Los dos conectados: aparece el selector de destino.
        assert!(panel.read_with(cx, |p, cx| p.available(cx) == (true, true)));

        // Mostrar un mensaje en el directo añade la fuente «Chat individual» a la escena.
        let key = chat.read_with(cx, |c, _| c.lines()[1].key);
        chat.update(cx, |c, cx| c.toggle_on_stream(key, cx));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        main.read_with(cx, |m, _| {
            let sources = &m.config.active_scene().sources;
            assert_eq!(sources.iter().filter(|s| matches!(s.kind, SourceKind::Chat(_))).count(), 1);
            assert_eq!(m.chat_highlight.as_ref().map(|h| h.name.as_str()), Some("viewer"));
        });
        // Otro mensaje lo sustituye sin duplicar la fuente; repetir lo quita.
        let other = chat.read_with(cx, |c, _| c.lines()[4].key);
        chat.update(cx, |c, cx| c.toggle_on_stream(other, cx));
        chat.update(cx, |c, cx| c.toggle_on_stream(other, cx));
        main.read_with(cx, |m, _| {
            assert_eq!(m.config.active_scene().sources.iter().filter(|s| matches!(s.kind, SourceKind::Chat(_))).count(), 1);
            assert!(m.chat_highlight.is_none());
        });
        // Un Super Chat sale en el directo con su importe y su color.
        let paid = chat.read_with(cx, |c, _| c.lines()[5].key);
        chat.update(cx, |c, cx| c.toggle_on_stream(paid, cx));
        main.read_with(cx, |m, _| {
            let shown = m.chat_highlight.as_ref().unwrap();
            assert_eq!((shown.name.as_str(), shown.background), ("Pedro · 5,00 €", Some(0x1DE9B6)));
        });
        // Responder escribe el nombre y elige su plataforma.
        cx.update_window(handle, |_, window, cx| {
            let laura = chat.read(cx).lines().iter().find_map(|l| match &l.line {
                Line::Message(m) if m.name == "Laura" => Some(m.clone()),
                _ => None,
            });
            panel.update(cx, |p, cx| {
                let message = laura.unwrap_or_else(|| unreachable!("sigue en el chat"));
                p.reply(&message, window, cx);
                assert_eq!(p.message.read(cx).value().as_ref(), "@Laura ");
                assert_eq!(p.targets(cx), (false, true), "sólo a YouTube");
                p.target = SendTarget::All;
                p.message.update(cx, |s, cx| s.set_value("", window, cx));
            });
        })
        .unwrap();

        // Con mucho chat la línea sale del historial, pero sigue en el directo
        // y moderar a su autor la quita.
        chat.update(cx, |c, cx| c.toggle_on_stream(key, cx));
        chat.update(cx, |c, cx| {
            for i in 0..600 {
                c.push(super::chat::Line::Notice(format!("línea {i}")), cx);
            }
        });
        assert!(chat.read_with(cx, |c, _| c.lines().iter().all(|l| l.key != key)));
        assert!(main.read_with(cx, |m, _| m.chat_highlight.is_some()));
        chat.update(cx, |c, cx| c.mark_deleted(|m| m.author == "viewer", cx));
        assert!(chat.read_with(cx, |c, _| c.on_stream.is_none()));
        assert!(main.read_with(cx, |m, _| m.chat_highlight.is_none()));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();

        // El formulario se rellena con la información del canal de Twitch.
        panel.read_with(cx, |p, cx| {
            assert_eq!(p.title.read(cx).value().as_ref(), "Programando SignalFrame");
            assert_eq!(p.tags.read(cx).value().as_ref(), "Español, programacion");
            assert_eq!(p.category_pick.as_ref().map(|c| c.id.as_str()), Some("1469308723"));
        });
        panel.update(cx, |p, cx| p.set_tab(1, cx));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let info = panel.read_with(cx, |p, cx| p.form_info(cx)).unwrap();
        assert_eq!(info.tags, ["Español", "programacion"]);

        // Ajustes → Emisión con las dos cuentas vinculadas.
        cx.update_window(handle, |_, window, cx| {
            main.update(cx, |m, cx| settings::open_tab(m, 0, window, cx));
            frame(window, cx);
            assert!(window.has_active_dialog(cx));
            window.close_dialog(cx);
        })
        .unwrap();

        // Autocompletado de comandos: «/ba» sugiere /ban; Tab/Intro lo completa.
        panel.update(cx, |p, cx| p.set_tab(0, cx));
        cx.update_window(handle, |_, window, cx| {
            panel.update(cx, |p, cx| {
                p.message.update(cx, |s, cx| s.set_value("/ba", window, cx));
                let names: Vec<_> = p.suggestions(cx).iter().map(|c| c.name).collect();
                assert_eq!(names, ["ban"]);
                p.on_enter(window, cx);
                assert_eq!(p.message.read(cx).value().as_ref(), "/ban ");
                assert!(p.suggestions(cx).is_empty());
            });
            frame(window, cx);
            // Un comando incompleto no se envía: avisa en el chat.
            panel.update(cx, |p, cx| p.on_enter(window, cx));
            frame(window, cx);
        })
        .unwrap();
        chat.read_with(cx, |c, _| {
            assert!(matches!(&c.lines().back().unwrap().line, Line::Error(e) if e.starts_with("Uso: /ban")));
        });

        // Ocultar el panel lo quita de la ventana.
        main.update(cx, |m, cx| m.toggle_chat_panel(cx));
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        assert!(shell.read_with(cx, |s, _| s.chat_panel().is_none()));
    }
}
