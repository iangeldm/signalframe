// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Panel inferior: escenas, fuentes, mezclador, destinos y barra de estado.

use super::*;
use super::super::White as _;
use crate::config::{REPLAY_SECONDS, duration_label};

pub(super) struct Dock {
    pub(super) main: Entity<MainView>,
    pub(super) columns: Entity<ResizableState>,
    /// Cada columna es una vista cacheada propia (ver `DockColumn`).
    pub(super) panels: [Entity<DockColumn>; 5],
    pub(super) meters: Entity<Meters>,
    /// Dónde quedó cada barra de los vúmetros (ver `paint_meter_levels`).
    pub(super) meter_slots: MeterSlots,
    /// Señal en el micrófono y en el audio del sistema, y si el micro llega
    /// saturado, al último repintado.
    pub(super) live: (bool, bool, bool),
    /// Ctrl pulsado: las escenas muestran su atajo (Ctrl+1…Ctrl+9).
    pub(super) scene_hints: bool,
    /// Botón de emisión: cuánto lleva pulsado (ver `Hold`).
    pub(super) hold: Hold,
    /// Se soltó antes de tiempo: debajo se recuerda que hay que mantenerlo.
    pub(super) hold_hint: bool,
    /// Al pulsar, inicia o detiene la emisión cuando se cumple el tiempo; al
    /// soltar, quita el aviso al rato. Soltar o volver a pulsar la cancela.
    pub(super) hold_task: Option<Task<()>>,
    /// Veces que se ha construido (para comprobar qué se repinta).
    #[cfg(test)]
    pub(super) renders: usize,
    pub(super) _subs: [Subscription; 4],
}

/// Qué muestra cada columna del panel inferior.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum DockPanel {
    Scenes,
    Sources,
    Mixer,
    Destinations,
    Controls,
}

impl DockPanel {
    const ALL: [DockPanel; 5] =
        [DockPanel::Scenes, DockPanel::Sources, DockPanel::Mixer, DockPanel::Destinations, DockPanel::Controls];
}

/// Una columna del panel inferior como vista cacheada propia. Cada una se
/// rehace sólo cuando cambia lo que muestra: en directo, el tick de cada
/// segundo rehace destinos y controles, no escenas, fuentes ni mezclador.
/// (GPUI rehace todas las vistas que contienen a una que cambia, así que con
/// el panel entero en una sola vista se reconstruían las cinco columnas.)
pub(super) struct DockColumn {
    pub(super) dock: WeakEntity<Dock>,
    pub(super) main: Entity<MainView>,
    pub(super) panel: DockPanel,
    #[cfg(test)]
    pub(super) renders: usize,
    pub(super) _subs: Vec<Subscription>,
}

impl DockColumn {
    pub(super) fn new(dock: WeakEntity<Dock>, main: Entity<MainView>, panel: DockPanel, cx: &mut Context<Self>) -> Self {
        let mut _subs = vec![cx.observe(&main, |_, _, cx| cx.notify())];
        if matches!(panel, DockPanel::Destinations | DockPanel::Controls) {
            // En directo: kbps y estado de cada destino, y lo que muestran los controles.
            let live = main.read(cx).live_signal.clone();
            _subs.push(cx.observe(&live, |_, _, cx| cx.notify()));
        }
        if panel == DockPanel::Mixer {
            let audio = main.read(cx).audio_signal.clone();
            _subs.push(cx.observe(&audio, |_, _, cx| cx.notify()));
        }
        Self {
            dock,
            main,
            panel,
            #[cfg(test)]
            renders: 0,
            _subs,
        }
    }
}

impl Render for DockColumn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.renders += 1;
        }
        let root = v_flex().size_full();
        let Some(dock) = self.dock.upgrade() else { return root };
        let main = self.main.clone();
        let d = dock.read(cx);
        let m = main.read(cx);
        let content = match self.panel {
            DockPanel::Scenes => d.scenes_panel(m, cx),
            DockPanel::Sources => d.sources_panel(m, cx),
            DockPanel::Mixer => d.mixer_panel(m, cx),
            DockPanel::Destinations => d.destinations_panel(m, cx),
            DockPanel::Controls => {
                // Relleno del botón de emisión: mientras se anima, un frame tras otro.
                let hold = d.hold.progress(cx.background_executor().now());
                match d.hold {
                    Hold::Idle => {}
                    Hold::Releasing { .. } if hold == 0. => {}
                    _ => window.request_animation_frame(),
                }
                d.controls_panel(m, hold, self.dock.clone(), cx)
            }
        };
        // Como raíz de una vista cacheada, ocupa todo el hueco de su columna.
        root.child(content)
    }
}

/// Lo que hay que mantener pulsado el botón para iniciar o detener la emisión.
pub const HOLD_TO_TOGGLE: Duration = Duration::from_millis(1200);
/// Lo que tarda la barra en vaciarse del todo al soltar antes de tiempo.
pub(super) const HOLD_RELEASE: Duration = Duration::from_millis(250);
/// Lo que se ve el aviso «Mantén pulsado…» tras soltar antes de tiempo.
pub(super) const HOLD_HINT: Duration = Duration::from_millis(2500);

/// Estado del botón de mantener pulsado. Mientras no está en reposo, el panel
/// se repinta en cada frame para animar el relleno (sólo dura lo que la pulsación).
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Hold {
    #[default]
    Idle,
    /// Pulsado desde este instante.
    Pressed(Instant),
    /// Soltado antes de tiempo: el relleno vuelve a cero desde `from`.
    Releasing { from: f32, at: Instant },
}

impl Hold {
    /// Fracción del botón rellena (0–1).
    pub(super) fn progress(self, now: Instant) -> f32 {
        let secs = |since: Instant| now.saturating_duration_since(since).as_secs_f32();
        match self {
            Hold::Idle => 0.,
            Hold::Pressed(at) => (secs(at) / HOLD_TO_TOGGLE.as_secs_f32()).min(1.),
            Hold::Releasing { from, at } => (from - secs(at) / HOLD_RELEASE.as_secs_f32()).max(0.),
        }
    }
}

/// Rectángulo de cada barra de los vúmetros (micro, sistema y máster; L y R)
/// y la zona visible que la recorta, según el último repintado del panel.
///
/// El panel inferior está cacheado y sólo pinta las pistas, que no cambian; el
/// nivel lo pinta encima `Shell` (que se reconstruye en cada frame de todos
/// modos). Así los vúmetros (~60 Hz) no reconstruyen el panel: GPUI repinta
/// una vista cacheada si cambia cualquiera de sus descendientes, y entonces
/// rehace también todas las que contiene.
pub(super) type MeterSlots = Rc<std::cell::RefCell<[Option<(Bounds<Pixels>, Bounds<Pixels>)>; 6]>>;

/// Barra de estado: vista cacheada propia, que se repinta cada segundo (CPU,
/// memoria, fps) sin reconstruir el resto de la ventana.
pub(super) struct StatusBar {
    pub(super) main: Entity<MainView>,
    /// Veces que se ha construido (para comprobar qué se repinta).
    #[cfg(test)]
    pub(super) renders: usize,
    pub(super) _subs: [Subscription; 2],
}

impl StatusBar {
    pub(super) fn new(main: Entity<MainView>, cx: &mut Context<Self>) -> Self {
        let ticker = main.read(cx).ticker.clone();
        let _subs = [cx.observe(&main, |_, _, cx| cx.notify()), cx.observe(&ticker, |_, _, cx| cx.notify())];
        Self {
            main,
            #[cfg(test)]
            renders: 0,
            _subs,
        }
    }
}

impl Render for StatusBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.renders += 1;
        }
        // Vista cacheada: se maqueta como raíz y necesita su ancho explícito.
        status_bar(&self.main, cx).w_full()
    }
}

/// Una columna del panel inferior. Las fijas conservan su ancho al cambiar el
/// tamaño de la ventana; las demás se reparten el espacio que queda.
pub(super) struct Column {
    pub(super) default: Option<f32>,
    pub(super) min: f32,
    pub(super) max: f32,
    pub(super) fixed: bool,
}

/// Escenas, fuentes, mezclador, destinos y controles.
pub(super) const COLUMNS: [Column; 5] = [
    Column { default: Some(190.), min: 140., max: 420., fixed: true },
    Column { default: None, min: 180., max: f32::MAX, fixed: false },
    Column { default: None, min: 220., max: f32::MAX, fixed: false },
    Column { default: None, min: 180., max: f32::MAX, fixed: false },
    Column { default: Some(236.), min: 200., max: 360., fixed: true },
];
/// Separación horizontal entre columnas (la mitad a cada lado de cada una).
pub(super) const COLUMN_GAP: f32 = 8.;

impl Dock {
    pub(super) fn new(main: Entity<MainView>, meters: Entity<Meters>, meter_slots: MeterSlots, cx: &mut Context<Self>) -> Self {
        let columns = cx.new(|_| ResizableState::default());
        let dock = cx.weak_entity();
        let panels = DockPanel::ALL.map(|panel| cx.new(|cx| DockColumn::new(dock.clone(), main.clone(), panel, cx)));
        let _subs = [
            // Los anchos guardados de las columnas.
            cx.observe(&main, |_, _, cx| cx.notify()),
            // De los vúmetros, el mezclador sólo muestra si hay señal; el nivel lo pinta `Shell`.
            cx.observe(&meters, |this: &mut Self, meters, cx| {
                let m = meters.read(cx);
                let live = (m.mic_live, m.system_live, m.mic_clipping);
                if live != this.live {
                    this.live = live;
                    this.notify_panel(DockPanel::Mixer, cx);
                }
            }),
            cx.observe(&columns, |_, _, cx| cx.notify()),
            // Recuerda los anchos al soltar un divisor.
            cx.subscribe(&columns, |this: &mut Self, columns, _: &ResizablePanelEvent, cx| {
                let sizes: Vec<f32> = columns.read(cx).sizes().iter().map(|w| f32::from(*w).round()).collect();
                this.main.update(cx, |m, cx| {
                    if sizes.len() == COLUMNS.len() && m.config.ui.dock_columns != sizes {
                        m.config.ui.dock_columns = sizes;
                        m.settings_changed(cx);
                    }
                });
            }),
        ];
        Self {
            main,
            columns,
            panels,
            meters,
            meter_slots,
            live: (false, false, false),
            scene_hints: false,
            hold: Hold::Idle,
            hold_hint: false,
            hold_task: None,
            #[cfg(test)]
            renders: 0,
            _subs,
        }
    }

    /// La columna `panel` muestra estado del propio panel (atajos, botón de emisión…).
    pub(super) fn notify_panel(&self, panel: DockPanel, cx: &mut Context<Self>) {
        self.panels[panel as usize].update(cx, |_, cx| cx.notify());
    }

    /// Pulsar el botón de emisión: si se mantiene `HOLD_TO_TOGGLE`, la inicia o la detiene.
    pub(super) fn press_stream(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hold = Hold::Pressed(cx.background_executor().now());
        self.hold_hint = false;
        self.hold_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(HOLD_TO_TOGGLE).await;
            this.update_in(cx, |dock, window, cx| {
                if !matches!(dock.hold, Hold::Pressed(_)) {
                    return;
                }
                dock.hold = Hold::Idle;
                dock.main.update(cx, |m, cx| m.toggle_stream(window, cx));
                dock.notify_panel(DockPanel::Controls, cx);
            })
            .ok();
        }));
        self.notify_panel(DockPanel::Controls, cx);
    }

    /// Soltar el botón (o salir de él) antes de tiempo: no hace nada, el relleno
    /// se vacía y debajo se recuerda que hay que mantenerlo pulsado.
    pub(super) fn release_stream(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.hold, Hold::Pressed(_)) {
            return;
        }
        let now = cx.background_executor().now();
        self.hold = Hold::Releasing { from: self.hold.progress(now), at: now };
        self.hold_hint = true;
        self.hold_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(HOLD_HINT).await;
            this.update(cx, |dock, cx| {
                dock.hold_hint = false;
                dock.notify_panel(DockPanel::Controls, cx);
            })
            .ok();
        }));
        self.notify_panel(DockPanel::Controls, cx);
    }

    pub(super) fn set_scene_hints(&mut self, show: bool, cx: &mut Context<Self>) {
        if self.scene_hints != show {
            self.scene_hints = show;
            self.notify_panel(DockPanel::Scenes, cx);
        }
    }

    /// Anchos con los que arrancan las columnas: los guardados, reajustados a
    /// la ventana actual (las fijas se respetan; las demás, en proporción).
    pub(super) fn initial_widths(saved: &[f32], available: f32) -> [Option<f32>; 5] {
        if saved.len() != COLUMNS.len() || saved.iter().any(|w| !w.is_finite() || *w <= 0.) {
            return COLUMNS.each_ref().map(|c| c.default);
        }
        let width = |ix: usize| saved[ix].clamp(COLUMNS[ix].min, COLUMNS[ix].max);
        let fixed: f32 = (0..COLUMNS.len()).filter(|&ix| COLUMNS[ix].fixed).map(width).sum();
        let flexible: f32 = (0..COLUMNS.len()).filter(|&ix| !COLUMNS[ix].fixed).map(width).sum();
        let scale = ((available - fixed) / flexible).max(0.);
        std::array::from_fn(|ix| {
            let c = &COLUMNS[ix];
            Some(if c.fixed { width(ix) } else { (width(ix) * scale).max(c.min) })
        })
    }
}

/// Divisor (entre columnas o sobre el panel inferior): una línea fina en
/// reposo y una barra de acento al pasar por encima o arrastrar.
pub(super) fn divider_handle() -> ResizeHandleRenderer {
    Rc::new(|handle, _, cx| {
        let (length, opacity) = match handle.state() {
            ResizeHandleState::Idle => (0., 0.),
            ResizeHandleState::Hovered => (36., 0.55),
            ResizeHandleState::Pressed => (52., 0.85),
            ResizeHandleState::Dragging => (72., 1.),
        };
        // Vertical: el tirador cambia alturas, así que la línea es horizontal.
        let horizontal = handle.axis() == Axis::Vertical;
        let line = div().flex_none().flex().bg(cx.theme().border);
        let line = if horizontal { line.h(px(1.)).w_full().justify_center() } else { line.w(px(1.)).h_full().items_center() };
        Some(
            line.when(length > 0., |line| {
                let bar = div().flex_none().rounded_full().bg(palette::accent()).opacity(opacity);
                line.child(if horizontal {
                    bar.h(px(3.)).mt(px(-1.)).w(px(length))
                } else {
                    bar.w(px(3.)).ml(px(-1.)).h(px(length))
                })
            })
            .into_any_element(),
        )
    })
}

pub(super) fn column(ix: usize, width: Option<f32>, content: Div) -> ResizablePanel {
    let c = &COLUMNS[ix];
    resizable_panel()
        .px(px(COLUMN_GAP / 2.))
        .size_range(px(c.min)..px(c.max))
        .when_some(width, |panel, w| panel.size(px(w)))
        .when(c.fixed, |panel| panel.fixed())
        .child(content.flex_1())
}

/// Lo que ocupa la barra de desplazamiento de un panel: sin este hueco tapa los
/// botones y los interruptores del borde derecho.
const SCROLL_GUTTER: Pixels = px(10.);

/// `title` y `title_en`: el título en español y en inglés. El selector de los
/// tests usa siempre el español.
pub(super) fn panel(
    title: &'static str,
    title_en: &'static str,
    actions: impl IntoElement,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    v_flex()
        // El selector sólo existe para comprobar en los tests que ocupa toda su columna.
        .debug_selector(move || format!("panel-{title}"))
        .h_full()
        .min_w_0()
        .overflow_hidden()
        .child(
            h_flex()
                .flex_none()
                .h(px(28.))
                .pl_3()
                .pr_1()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(theme.muted_foreground)
                        .child(tr(title, title_en).to_uppercase()),
                )
                .child(actions),
        )
        .child(div().flex_1().min_h_0().child(body))
}

/// Abre los filtros de una entrada; en blanco si tiene alguno activado.
fn filters_button(id: ElementId, main: &Entity<MainView>, m: &MainView, input: AudioInputId) -> Button {
    let active = m.config.audio.filters(input).iter().any(|slot| slot.enabled);
    Button::new(id)
        .ghost()
        .xsmall()
        .icon(lucide("settings-2"))
        .when(!active, |b| b.opacity(0.5))
        .tooltip(tr("Filtros de audio", "Audio filters"))
        .on_click(on(main, move |m, _: &ClickEvent, window, cx| audio_filters::open(m, input, window, cx)))
}

pub(super) fn tool(id: &'static str, icon: impl Into<Icon>, tip: &'static str) -> Button {
    Button::new(id).ghost().xsmall().icon(icon.into()).tooltip(tip)
}

/// Icono del set Lucide incluido en gpui-kit que no tiene variante en `IconName`.
/// Opción de menú contextual que actúa sobre `MainView`.
pub(super) fn menu_item(
    main: &WeakEntity<MainView>,
    label: &'static str,
    f: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) + 'static,
) -> PopupMenuItem {
    let main = main.clone();
    PopupMenuItem::new(label).on_click(move |_, window, cx| {
        main.update(cx, |m, cx| f(m, window, cx)).ok();
    })
}

pub(super) fn scene_menu(menu: PopupMenu, main: &WeakEntity<MainView>, id: u64, can_paste: bool, can_delete: bool) -> PopupMenu {
    menu.item(menu_item(main, tr("Copiar escena", "Copy scene"), move |m, window, cx| m.copy_scene(id, window, cx)).action(Box::new(CopyItem)))
        .item(
            menu_item(main, tr("Pegar", "Paste"), move |m, _, cx| {
                m.focus_scene(id, cx);
                m.paste(cx);
            })
            .action(Box::new(PasteItem))
            .disabled(!can_paste),
        )
        .item(menu_item(main, tr("Duplicar", "Duplicate"), move |m, _, cx| {
            m.focus_scene(id, cx);
            m.duplicate_scene(cx);
        }))
        .separator()
        .item(menu_item(main, tr("Renombrar…", "Rename…"), move |m, window, cx| {
            m.focus_scene(id, cx);
            dialogs::rename_scene(m, window, cx);
        }))
        .item(
            menu_item(main, tr("Eliminar", "Delete"), move |m, _, cx| {
                m.focus_scene(id, cx);
                m.delete_scene(cx);
            })
            .disabled(!can_delete),
        )
}

pub(super) fn source_menu(menu: PopupMenu, main: &WeakEntity<MainView>, id: u64, can_paste: bool) -> PopupMenu {
    menu.item(menu_item(main, tr("Copiar fuente", "Copy source"), move |m, window, cx| m.copy_source(id, window, cx)).action(Box::new(CopyItem)))
        .item(menu_item(main, tr("Pegar", "Paste"), |m, _, cx| m.paste(cx)).action(Box::new(PasteItem)).disabled(!can_paste))
        .separator()
        .item(menu_item(main, tr("Propiedades…", "Properties…"), move |m, window, cx| {
            m.focus_source(id, cx);
            dialogs::edit_source(m, id, window, cx);
        }))
        .item(
            menu_item(main, tr("Eliminar", "Delete"), move |m, _, cx| {
                m.focus_source(id, cx);
                m.delete_selected(cx);
            })
            .action(Box::new(DeleteSelected)),
        )
}

/// Problemas que conviene revisar antes de emitir (vacío: todo en orden).
pub fn preflight_problems(config: &Config, mic_live: bool, health: &[(u64, FrameHealth)]) -> Vec<String> {
    let mut problems = Vec::new();
    let audio = &config.audio;
    if audio.mic_enabled && audio.mic_muted {
        problems.push(tr("El micrófono está silenciado.", "The microphone is muted.").to_string());
    } else if audio.mic_enabled && !mic_live {
        problems.push(
            tr(
                "El micrófono no recibe señal: revisa que esté conectado y que SignalFrame tenga permiso.",
                "The microphone has no signal: check that it's connected and that SignalFrame has permission.",
            )
            .into(),
        );
    }
    let scene = config.active_scene();
    for (id, state) in health {
        let Some(source) = scene.sources.iter().find(|s| s.id == *id) else { continue };
        match state {
            FrameHealth::Missing => problems.push(trf!(
                "«{}» no muestra imagen: revisa el permiso, el dispositivo o la ventana capturada.",
                "“{}” shows no image: check the permission, the device or the captured window.",
                source.name
            )),
            FrameHealth::Black => problems.push(trf!("«{}» se ve en negro.", "“{}” is showing black.", source.name)),
            FrameHealth::Ok => {}
        }
    }
    for dest in config.destinations.iter().filter(|d| d.enabled) {
        if dest.key.trim().is_empty() {
            problems.push(trf!("{}: falta la clave de emisión.", "{}: stream key missing.", dest.name));
        } else if dest.server.trim().is_empty() {
            problems.push(trf!("{}: falta la URL del servidor.", "{}: server URL missing.", dest.name));
        } else if config.dest_canvas(dest) == Canvas::Main
            && config.output.encoder.is_hevc()
            && !dest.platform.supports_hevc()
            && !dest.uses_enhanced(config)
        {
            problems.push(trf!(
                "{} no admite HEVC: elige H.264 en Ajustes → Salida.",
                "{} doesn't support HEVC: choose H.264 in Settings → Output.",
                dest.name
            ));
        }
        let size = config.canvas_size(config.dest_canvas(dest));
        if let Some(limits) = dest.platform.video_limits_exceeded(size, config.video.fps) {
            problems.push(trf!(
                "{} sólo admite vídeo {limits}: cámbialo en Ajustes → Vídeo.",
                "{} only takes {limits} video: change it in Settings → Video.",
                dest.name
            ));
        }
        if dest.test_mode() {
            problems.push(trf!(
                "{} está en modo prueba: no saldrás en directo ahí.",
                "{} is in test mode: you won't go live there.",
                dest.name
            ));
        }
    }
    problems
}

/// "1.234" (separador de miles español; en inglés, "1,234").
pub fn format_count(n: u64) -> String {
    let separator = if crate::i18n::is_english() { ',' } else { '.' };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(c);
    }
    out
}

/// Cada cuenta atrás de todas las escenas y si se ve (visible en la escena activa).
pub(super) fn countdowns_shown(config: &Config) -> HashMap<u64, bool> {
    config
        .scenes
        .iter()
        .flat_map(|scene| {
            let active = scene.id == config.active_scene;
            scene
                .sources
                .iter()
                .filter(|s| matches!(s.kind, SourceKind::Countdown(_)))
                .map(move |s| (s.id, active && s.visible))
        })
        .collect()
}

/// Lo que influye en el tamaño de la caja de una cuenta atrás (no los colores).
pub(super) fn countdown_layout(c: &Countdown) -> (Vec<String>, CountdownStyle) {
    let mut style = c.style.clone();
    (style.rgb, style.bg_rgb, style.bg_opacity, style.bg_radius) = (0, 0, 0., 0.);
    if !style.background {
        style.bg_padding = 0.;
    }
    (c.layout_texts(), style)
}

pub(super) fn relayout_countdown(source: &mut Source, before: &Countdown, after: &Countdown) -> bool {
    if countdown_layout(before) == countdown_layout(after) {
        return false;
    }
    let Some(new) = compositor::countdown_size(after) else { return false };
    // Escala actual de la caja respecto a su contenido: se conserva al cambiar el texto.
    let old = compositor::countdown_size(before).unwrap_or(new);
    let scale = (source.w / old.0.max(1.)).min(source.h / old.1.max(1.));
    let (w, h) = ((new.0 * scale).round().max(1.), (new.1 * scale).round().max(1.));
    let (cx, cy) = (source.x + source.w / 2., source.y + source.h / 2.);
    source.set_rect(((cx - w / 2.).round(), (cy - h / 2.).round(), w, h));
    true
}

pub(super) fn source_icon(kind: &SourceKind) -> Icon {
    match kind {
        SourceKind::Display { .. } => AppIcon::Monitor.icon(),
        SourceKind::Window { .. } => AppIcon::Window.icon(),
        SourceKind::Camera { .. } => AppIcon::Camera.icon(),
        SourceKind::Image { .. } => AppIcon::Image.icon(),
        SourceKind::Video { .. } => AppIcon::Film.icon(),
        SourceKind::Color { .. } => Icon::new(IconName::Palette),
        SourceKind::Text { .. } => AppIcon::Type.icon(),
        SourceKind::Countdown(_) => AppIcon::Timer.icon(),
        SourceKind::Chat(_) => AppIcon::MessageSquare.icon(),
        SourceKind::ChatFeed(_) => AppIcon::MessagesSquare.icon(),
        SourceKind::Browser(_) => lucide("globe"),
        SourceKind::TwitchAlerts(_) => super::super::twitch_glyph(),
    }
}

impl Dock {
    pub(super) fn scenes_panel(&self, m: &MainView, cx: &App) -> Div {
        let main = &self.main;
        let theme = cx.theme();
        let actions = h_flex()
            .gap_0p5()
            .child({
                let weak = main.downgrade();
                tool("scene-add", IconName::Plus, tr("Nueva escena", "New scene")).dropdown_menu(move |menu, _, _| {
                    let menu = menu
                        .item(menu_item(&weak, tr("Escena vacía", "Empty scene"), |m, _, cx| m.add_scene(cx)))
                        .separator()
                        .label(tr("Plantillas", "Templates"));
                    SceneTemplate::ALL.into_iter().fold(menu, |menu, template| {
                        menu.item(menu_item(&weak, template.label(), move |m, _, cx| m.add_template(template, cx)))
                    })
                })
            })
            .child(tool("scene-dup", IconName::Copy, tr("Duplicar escena", "Duplicate scene")).on_click(on(main, |m, _: &ClickEvent, _, cx| m.duplicate_scene(cx))))
            .child(
                tool("scene-rename", AppIcon::Pencil.icon(), tr("Renombrar escena", "Rename scene"))
                    .on_click(on(main, |m, _: &ClickEvent, window, cx| dialogs::rename_scene(m, window, cx))),
            )
            .child(
                tool("scene-del", IconName::Delete, tr("Eliminar escena", "Delete scene"))
                    .disabled(m.config.scenes.len() <= 1)
                    .on_click(on(main, |m, _: &ClickEvent, _, cx| m.delete_scene(cx))),
            );
        let can_paste = m.has_clip();
        let can_delete = m.config.scenes.len() > 1;
        let rows = m.config.scenes.iter().enumerate().map(|(ix, scene)| {
            let active = scene.id == m.config.active_scene;
            let id = scene.id;
            h_flex()
                .id(("scene", ix))
                .h(px(30.))
                .px_2()
                .gap_2()
                .rounded(theme.radius)
                .cursor_pointer()
                .when(active, |el| el.bg(palette::row_selected()).text_color(palette::on_selected()).font_semibold())
                .when(!active, |el| el.hover(|s| s.bg(palette::row_hover())))
                .on_click(on(main, move |m, _: &ClickEvent, _, cx| m.focus_scene(id, cx)))
                .on_mouse_down(MouseButton::Right, on(main, move |m, _: &MouseDownEvent, _, cx| m.focus_scene(id, cx)))
                .child(
                    div()
                        .size(px(6.))
                        .rounded_full()
                        .bg(if active { palette::brand() } else { theme.border }),
                )
                .child(div().flex_1().min_w_0().truncate().text_sm().child(scene.name.clone()))
                .when(self.scene_hints && ix < 9, |el| {
                    let color = if active { palette::on_selected_muted() } else { theme.muted_foreground };
                    el.child(div().text_xs().text_color(color).child(format!("Ctrl+{}", ix + 1)))
                })
                .context_menu({
                    let weak = main.downgrade();
                    move |menu, _, _| scene_menu(menu, &weak, id, can_paste, can_delete)
                })
        });
        let list = v_flex().size_full().p_1().pr(SCROLL_GUTTER).gap_0p5().overflow_y_scrollbar().children(rows);
        let body = div().id("scenes-list").size_full().child(list).context_menu({
            let weak = main.downgrade();
            move |menu, _, _| {
                menu.item(menu_item(&weak, tr("Nueva escena", "New scene"), |m, _, cx| m.add_scene(cx)))
                    .item(menu_item(&weak, tr("Pegar", "Paste"), |m, _, cx| m.paste(cx)).action(Box::new(PasteItem)).disabled(!can_paste))
            }
        });
        panel("Escenas", "Scenes", actions, body, cx)
    }

    pub(super) fn sources_panel(&self, m: &MainView, cx: &App) -> Div {
        let main = &self.main;
        let theme = cx.theme();
        let has_selection = m.selected.is_some();
        let weak = main.downgrade();
        let add = |button: Button| {
            let weak = weak.clone();
            button.icon(IconName::Plus).dropdown_menu(move |menu, _, _| {
                let item = |label: &'static str, icon: Icon, kind: dialogs::NewSource| {
                    let weak = weak.clone();
                    PopupMenuItem::new(label).icon(icon.mr_1()).on_click(move |_, window, cx| {
                        weak.update(cx, |m, cx| dialogs::add_source(m, kind, window, cx)).ok();
                    })
                };
                menu.item(item(tr("Captura de pantalla", "Screen capture"), AppIcon::Monitor.icon(), dialogs::NewSource::Display))
                    .item(item(tr("Captura de ventana", "Window capture"), AppIcon::Window.icon(), dialogs::NewSource::Window))
                    .item(item(tr("Dispositivo de vídeo", "Video device"), AppIcon::Camera.icon(), dialogs::NewSource::Camera))
                    .separator()
                    .item(item(tr("Imagen", "Image"), AppIcon::Image.icon(), dialogs::NewSource::Image))
                    .item(item(tr("Vídeo", "Video"), AppIcon::Film.icon(), dialogs::NewSource::Video))
                    .item(item(tr("Texto", "Text"), AppIcon::Type.icon(), dialogs::NewSource::Text))
                    .item(item("Color", Icon::new(IconName::Palette), dialogs::NewSource::Color))
                    .item(item(tr("Cuenta atrás", "Countdown"), AppIcon::Timer.icon(), dialogs::NewSource::Countdown))
                    .item(item("Chat", AppIcon::MessagesSquare.icon(), dialogs::NewSource::ChatFeed))
                    .item(item(tr("Chat individual", "Chat message"), AppIcon::MessageSquare.icon(), dialogs::NewSource::Chat))
                    .item(item(tr("Alertas de Twitch", "Twitch alerts"), super::super::twitch_glyph(), dialogs::NewSource::TwitchAlerts))
                    .item(item(tr("Navegador (web)", "Browser (web)"), lucide("globe"), dialogs::NewSource::Browser))
            })
        };
        let actions = h_flex()
            .gap_0p5()
            .child(add(Button::new("source-add").ghost().xsmall().tooltip(tr("Añadir fuente", "Add source"))))
            .child(
                tool("source-up", IconName::ArrowUp, tr("Traer adelante", "Bring forward"))
                    .disabled(!has_selection)
                    .on_click(on(main, |m, _: &ClickEvent, _, cx| m.reorder_selected(1, cx))),
            )
            .child(
                tool("source-down", IconName::ArrowDown, tr("Enviar atrás", "Send backward"))
                    .disabled(!has_selection)
                    .on_click(on(main, |m, _: &ClickEvent, _, cx| m.reorder_selected(-1, cx))),
            )
            .child(
                tool("source-props", IconName::Settings2, tr("Propiedades", "Properties"))
                    .disabled(!has_selection)
                    .on_click(on(main, |m, _: &ClickEvent, window, cx| {
                        if let Some(id) = m.selected {
                            dialogs::edit_source(m, id, window, cx);
                        }
                    })),
            )
            .child(
                tool("source-del", IconName::Delete, tr("Eliminar fuente (⌫)", "Delete source (⌫)"))
                    .disabled(!has_selection)
                    .on_click(on(main, |m, _: &ClickEvent, _, cx| m.delete_selected(cx))),
            );
        let can_paste = matches!(m.clipboard, Some(Clip::Source(_)));
        // La lista muestra primero la fuente que queda delante.
        let now = now_ms();
        let editing = m.editing_canvas();
        let rows = m.config.active_scene().sources.iter().rev().enumerate().map(|(ix, source)| {
            let id = source.id;
            let selected = m.selected == Some(id);
            let visible = source.layout(editing).visible;
            // Sobre la fila blanca, todo en negro.
            let (strong, soft) = if selected {
                (palette::on_selected(), palette::on_selected_muted())
            } else {
                (theme.foreground, theme.muted_foreground)
            };
            let dim = if visible { strong } else { soft };
            let row_button = move |button: Button| {
                if !selected {
                    return button.ghost();
                }
                button.custom(
                    ButtonCustomVariant::new(cx)
                        .foreground(palette::on_selected())
                        .hover(palette::on_selected().opacity(0.1))
                        .active(palette::on_selected().opacity(0.18)),
                )
            };
            let countdown = match &source.kind {
                SourceKind::Countdown(c) => Some((c.is_running(now), c.state == CountdownState::Stopped)),
                _ => None,
            };
            let dragged = DraggedSource { id, row: ix, name: source.name.clone().into(), icon: source_icon(&source.kind) };
            h_flex()
                .id(("source", ix))
                .debug_selector(move || format!("source-row-{ix}"))
                .h(px(30.))
                .pl_2()
                .pr_1()
                // El hueco de la raya que marca dónde caerá una fuente arrastrada.
                .py(px(2.))
                .gap_2()
                .rounded(theme.radius)
                .cursor_pointer()
                .when(selected, |el| el.bg(palette::row_selected()))
                .when(!selected, |el| el.hover(|s| s.bg(palette::row_hover())))
                .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                // Raya arriba si sube (queda delante) y abajo si baja.
                .drag_over::<DraggedSource>(move |style, dragged, _, _| match dragged.row.cmp(&ix) {
                    std::cmp::Ordering::Greater => style.border_t_2().pt_0().border_color(palette::accent()),
                    std::cmp::Ordering::Less => style.border_b_2().pb_0().border_color(palette::accent()),
                    std::cmp::Ordering::Equal => style,
                })
                .on_drop(on(main, move |m, dragged: &DraggedSource, _, cx| m.drop_source(dragged.id, id, cx)))
                .on_click(on(main, move |m, ev: &ClickEvent, window, cx| {
                    m.focus_source(id, cx);
                    if ev.click_count() >= 2 {
                        dialogs::edit_source(m, id, window, cx);
                    }
                }))
                .on_mouse_down(MouseButton::Right, on(main, move |m, _: &MouseDownEvent, _, cx| m.focus_source(id, cx)))
                .child(source_icon(&source.kind).small().text_color(soft))
                .child(div().flex_1().min_w_0().truncate().text_sm().text_color(dim).child(source.name.clone()))
                .when_some(countdown, |el, (running, stopped)| {
                    el.child(
                        row_button(Button::new(("source-timer", ix)))
                            .xsmall()
                            .icon(if running { AppIcon::Pause.icon() } else { AppIcon::Play.icon() })
                            .tooltip(if running { tr("Pausar cuenta atrás", "Pause countdown") } else { tr("Iniciar cuenta atrás", "Start countdown") })
                            .on_click(on(main, move |m, _: &ClickEvent, _, cx| m.countdown_toggle(id, cx))),
                    )
                    // Siempre presente (deshabilitado si está parada) para que los
                    // botones de la fila no se desplacen al pulsar play.
                    .child(
                        row_button(Button::new(("source-timer-reset", ix)))
                            .xsmall()
                            .icon(AppIcon::RotateCcw.icon())
                            .tooltip(tr("Reiniciar cuenta atrás", "Reset countdown"))
                            .disabled(stopped)
                            .on_click(on(main, move |m, _: &ClickEvent, _, cx| m.countdown_reset(id, cx))),
                    )
                })
                .child(
                    row_button(Button::new(("source-lock", ix)))
                        .xsmall()
                        .icon(if source.locked { AppIcon::Lock.icon() } else { AppIcon::Unlock.icon() })
                        .tooltip(if source.locked { tr("Desbloquear", "Unlock") } else { tr("Bloquear posición", "Lock position") })
                        .on_click(on(main, move |m, _: &ClickEvent, _, cx| {
                            m.change_source(id, cx, |s| {
                                s.locked = !s.locked;
                                true
                            })
                        })),
                )
                .child(
                    row_button(Button::new(("source-eye", ix)))
                        .xsmall()
                        .icon(if visible { IconName::Eye } else { IconName::EyeOff })
                        .tooltip(if visible { tr("Ocultar", "Hide") } else { tr("Mostrar", "Show") })
                        .on_click(on(main, move |m, _: &ClickEvent, _, cx| {
                            m.change_source_view(id, cx, |s| {
                                s.visible = !s.visible;
                                true
                            })
                        })),
                )
                .context_menu({
                    let weak = main.downgrade();
                    move |menu, _, _| source_menu(menu, &weak, id, can_paste)
                })
        });
        let list = v_flex().size_full().p_1().pr(SCROLL_GUTTER).gap_0p5().overflow_y_scrollbar().children(rows);
        let empty = m.config.active_scene().sources.is_empty().then(|| {
            v_flex()
                .absolute()
                .inset_0()
                .items_center()
                .justify_center()
                .gap_2()
                .px_4()
                .text_center()
                .child(div().text_sm().font_medium().child(tr("Escena vacía", "Empty scene")))
                .child(div().text_xs().text_color(theme.muted_foreground).child(tr(
                    "Añade la pantalla, un juego, tu cámara o un texto.",
                    "Add your screen, a game, your camera or some text.",
                )))
                .child(
                    div()
                        .debug_selector(|| "source-add-first".into())
                        .child(add(Button::new("source-add-first").small().white().label(tr("Añadir fuente", "Add source")))),
                )
        });
        let body = div().id("sources-list").relative().size_full().child(list).children(empty).context_menu({
            let weak = main.downgrade();
            move |menu, _, _| menu.item(menu_item(&weak, tr("Pegar", "Paste"), |m, _, cx| m.paste(cx)).action(Box::new(PasteItem)).disabled(!can_paste))
        });
        panel("Fuentes", "Sources", actions, body, cx)
    }

    /// Par de barras L/R (huecos `slot` y `slot + 1` de `meter_slots`). Activas,
    /// el fondo deja ver tenue la escala de color (verde → amarillo → rojo según
    /// la zona de dB) y el nivel la pinta entera encima; desactivadas o en
    /// silencio, en gris. Aquí sólo se pinta la pista, que no cambia: el nivel
    /// lo pinta `paint_meter_levels` en la posición que se anota aquí.
    pub(super) fn meter(&self, slot: usize, active: bool, cx: &App) -> Div {
        let theme = cx.theme();
        let bar = |slot: usize| {
            let slots = self.meter_slots.clone();
            let track = div().relative().h(px(4.)).w_full().rounded_full().bg(theme.muted).overflow_hidden();
            track.when(active, |track| track.child(meter_scale(0., 0.2))).child(
                canvas(
                    move |bounds, window, _| {
                        slots.borrow_mut()[slot] = Some((bounds, window.content_mask().bounds));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
        };
        v_flex().gap(px(3.)).child(bar(slot)).child(bar(slot + 1))
    }

    /// Selector del micrófono del mezclador. Los dispositivos se vuelven a listar al
    /// abrirlo, así aparece lo que se acabe de enchufar.
    pub(super) fn mic_device_menu(&self, m: &MainView) -> impl IntoElement {
        let current = m.config.audio.mic_device.clone();
        let label = settings::mic_choices(&m.mics, m.default_mic.as_ref(), &current)
            .into_iter()
            .find(|(_, id)| *id == current)
            .map(|(label, _)| label)
            .unwrap_or_default();
        let weak = self.main.downgrade();
        Button::new("mixer-mic-device")
            .ghost()
            .xsmall()
            .max_w_full()
            .icon(IconName::Mic)
            .label(label)
            .dropdown_caret(true)
            .tooltip(tr("Dispositivo de entrada", "Input device"))
            .dropdown_menu(move |mut menu, _, cx| {
                // Usa la caché refrescada cada segundo en segundo plano para no bloquear
                // el hilo de la UI en CoreAudio al abrir el menú.
                let (mics, default, current) = weak
                    .read_with(cx, |m, _| (m.mics.clone(), m.default_mic.clone(), m.config.audio.mic_device.clone()))
                    .unwrap_or_default();
                for (label, id) in settings::mic_choices(&mics, default.as_ref(), &current) {
                    let weak = weak.clone();
                    let checked = id == current;
                    menu = menu.item(PopupMenuItem::new(label).checked(checked).on_click(move |_, _, cx| {
                        weak.update(cx, |m, cx| {
                            m.config.audio.mic_device = id.clone();
                            m.audio_changed(cx);
                        })
                        .ok();
                    }));
                }
                menu
            })
    }

    pub(super) fn mixer_panel(&self, m: &MainView, cx: &App) -> Div {
        let main = &self.main;
        let theme = cx.theme();
        let audio = &m.config.audio;
        let meters = self.meters.read(cx);
        let channel = |id: &'static str,
                       name: &'static str,
                       source: AnyElement,
                       enabled: bool,
                       muted: bool,
                       volume: f32,
                       live: bool,
                       clipping: bool,
                       slot: usize,
                       slider: &Entity<SliderState>,
                       icons: (Icon, Icon),
                       input: AudioInputId,
                       toggle: fn(&mut MainView),
                       enable: fn(&mut MainView)| {
            let db = if volume <= 0.001 { "-∞ dB".to_string() } else { format!("{:+.1} dB", 20. * volume.log10()) };
            let state = if !enabled {
                tr("desactivado", "disabled")
            } else if live {
                ""
            } else {
                tr("sin señal", "no signal")
            };
            // Lo que llega recortado del dispositivo no se puede reparar aquí.
            let clipping = enabled && live && clipping;
            v_flex()
                .gap_1p5()
                .px_3()
                .py_2()
                .child(
                    h_flex()
                        .justify_between()
                        .child(
                            h_flex()
                                .gap_2()
                                .child(div().text_sm().child(name))
                                .child(div().text_xs().text_color(theme.muted_foreground).child(state))
                                .when(clipping, |el| {
                                    el.child(
                                        div()
                                            .id((id, 2usize))
                                            .text_xs()
                                            .text_color(palette::live())
                                            .child(tr("satura", "clipping"))
                                            .tooltip(|window, cx| {
                                                Tooltip::new(tr(
                                                    "La señal ya llega recortada del micrófono o de la interfaz. \
                                                     Baja su ganancia de entrada (o el volumen de entrada en \
                                                     Configuración → Sistema → Sonido) hasta que deje de aparecer.",
                                                    "The signal is already clipped when it leaves the microphone \
                                                     or the interface. Lower its input gain (or the input volume \
                                                     in Settings → System → Sound) until this goes away.",
                                                ))
                                                .build(window, cx)
                                            }),
                                    )
                                }),
                        )
                        .when(!enabled, |el| {
                            el.child(Button::new((id, 1usize)).xsmall().secondary().font_semibold().label(tr("Activar", "Enable")).on_click(on(
                                main,
                                move |m, _: &ClickEvent, _, cx| {
                                    enable(m);
                                    m.audio_changed(cx);
                                },
                            )))
                        })
                        .when(enabled, |el| el.child(div().text_xs().text_color(theme.muted_foreground).child(db))),
                )
                .child(source)
                .child(self.meter(slot, enabled && !muted, cx))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new(id)
                                .ghost()
                                .xsmall()
                                .icon(if muted { icons.1 } else { icons.0 })
                                .when(muted, |b| b.text_color(palette::live()))
                                .tooltip(if muted { tr("Activar sonido", "Unmute") } else { tr("Silenciar", "Mute") })
                                .on_click(on(main, move |m, _: &ClickEvent, _, cx| {
                                    toggle(m);
                                    m.audio_changed(cx);
                                })),
                        )
                        .child(div().flex_1().child(Slider::new(slider).disabled(!enabled)))
                        .child(filters_button((id, 3usize).into(), main, m, input)),
                )
        };
        let talking_muted = m.tools.talking_muted;
        let extras = audio.extras.iter().map(|extra| self.extra_channel(extra, m, cx));
        let body = v_flex()
            .size_full()
            .pr(SCROLL_GUTTER)
            .overflow_y_scrollbar()
            .when(talking_muted, |el| {
                el.child(
                    div()
                        .px_3()
                        .pt_2()
                        .text_xs()
                        .font_semibold()
                        .text_color(palette::live())
                        .child(tr("Estás hablando con el micro silenciado", "You're talking while muted")),
                )
            })
            .child(channel(
                "mute-mic",
                tr("Micrófono", "Microphone"),
                // El selector sólo existe para localizar el desplegable en los tests de clic.
                h_flex().min_w_0().debug_selector(|| "mixer-mic-device".into()).child(self.mic_device_menu(m)).into_any_element(),
                audio.mic_enabled,
                audio.mic_muted,
                audio.mic_volume,
                meters.mic_live,
                meters.mic_clipping,
                0,
                &m.mic_slider,
                (Icon::new(IconName::Mic), AppIcon::MicOff.icon()),
                AudioInputId::Mic,
                |m| m.config.audio.mic_muted = !m.config.audio.mic_muted,
                |m| m.config.audio.mic_enabled = true,
            ))
            .child(div().h(px(1.)).mx_3().bg(theme.border))
            .child(channel(
                "mute-system",
                tr("Audio del sistema", "System audio"),
                // No hay dispositivo que elegir: se captura la mezcla de todo el equipo.
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .truncate()
                    .child(tr(
                        "Todo lo que suena en el equipo (excepto SignalFrame)",
                        "Everything playing on the computer (except SignalFrame)",
                    ))
                    .into_any_element(),
                audio.system_enabled,
                audio.system_muted,
                audio.system_volume,
                meters.system_live,
                false,
                2,
                &m.system_slider,
                (AppIcon::Volume.icon(), AppIcon::VolumeOff.icon()),
                AudioInputId::System,
                |m| m.config.audio.system_muted = !m.config.audio.system_muted,
                |m| m.config.audio.system_enabled = true,
            ))
            .child(div().h(px(1.)).mx_3().bg(theme.border))
            .children(extras)
            .children(m.sound_buttons(&main.downgrade(), cx))
            .child(
                v_flex()
                    .gap_1p5()
                    .px_3()
                    .py_2()
                    .child(div().text_xs().text_color(theme.muted_foreground).child(tr("Salida (máster)", "Output (master)")))
                    .child(self.meter(4, true, cx)),
            );
        let sounds = tool("audio-sounds", lucide("music"), tr("Sonidos", "Sounds"))
            .on_click(on(main, |m, _: &ClickEvent, window, cx| sounds::open(m, window, cx)));
        let add = tool("audio-add", IconName::Plus, tr("Añadir una aplicación u otro micrófono", "Add an app or another microphone"))
            .on_click(on(main, |m, _: &ClickEvent, window, cx| audio_filters::open_picker(m, window, cx)));
        panel("Mezclador de audio", "Audio mixer", h_flex().gap_1().child(sounds).child(add), body, cx)
    }

    /// Canal de una entrada adicional: nombre, señal, silencio, volumen y filtros.
    fn extra_channel(&self, extra: &crate::config::ExtraAudio, m: &MainView, cx: &App) -> Div {
        let main = &self.main;
        let theme = cx.theme();
        let id = extra.id;
        let key = id as usize;
        let live = m.tools.extras_live.contains(&id);
        let db = if extra.volume <= 0.001 { "-∞ dB".to_string() } else { format!("{:+.1} dB", 20. * extra.volume.log10()) };
        v_flex()
            .gap_1p5()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .gap_2()
                    .child(div().min_w_0().truncate().text_sm().child(extra.name.clone()))
                    .when(!live, |el| {
                        el.child(div().text_xs().text_color(theme.muted_foreground).child(tr("sin señal", "no signal")))
                    })
                    .child(div().flex_1())
                    .child(div().text_xs().text_color(theme.muted_foreground).child(db))
                    .child(
                        Button::new(("extra-del", key))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Delete)
                            .tooltip(tr("Quitar del mezclador", "Remove from the mixer"))
                            .on_click(on(main, move |m, _: &ClickEvent, _, cx| m.remove_extra_audio(id, cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new(("extra-mute", key))
                            .ghost()
                            .xsmall()
                            .icon(if extra.muted { AppIcon::VolumeOff.icon() } else { AppIcon::Volume.icon() })
                            .when(extra.muted, |b| b.text_color(palette::live()))
                            .tooltip(if extra.muted { tr("Activar sonido", "Unmute") } else { tr("Silenciar", "Mute") })
                            .on_click(on(main, move |m, _: &ClickEvent, _, cx| {
                                if let Some(extra) = m.config.audio.extras.iter_mut().find(|e| e.id == id) {
                                    extra.muted = !extra.muted;
                                }
                                m.audio_changed(cx);
                            })),
                    )
                    .children(m.tools.extra_sliders.get(&id).map(|(slider, _)| div().flex_1().child(Slider::new(slider))))
                    .child(filters_button(("extra-filters", key).into(), main, m, AudioInputId::Extra(id))),
            )
    }

    pub(super) fn destination_row(&self, ix: usize, dest: &Destination, m: &MainView, cx: &App) -> Stateful<Div> {
        let main = &self.main;
        let theme = cx.theme();
        let id = dest.id;
        let stat = m.dest_stats(id);
        // Una señal vertical sigue siéndolo aunque el lienzo esté apagado (se enciende con ella).
        let canvas = if dest.needs_vertical() { Canvas::Vertical } else { m.config.dest_canvas(dest) };
        // Twitch con Enhanced Broadcasting lleva sus propios codificadores.
        let enhanced = dest.uses_enhanced(&m.config);
        let enhanced_state = if enhanced && m.stats.streaming { m.stats.enhanced.clone() } else { None };
        let hevc_unsupported = !enhanced
            && canvas == Canvas::Main
            && m.config.output.encoder.is_hevc()
            && !dest.platform.supports_hevc();
        let video_limits = dest.platform.video_limits_exceeded(m.config.canvas_size(canvas), m.config.video.fps);
        let over_bitrate = !enhanced && m.config.canvas_bitrate(canvas) > dest.platform.max_bitrate_kbps();
        let (status, status_color, detail): (String, Hsla, Option<String>) = match stat.and_then(|s| Some((s, s.state.clone()?))) {
            Some((s, DestState::Live)) => {
                let dropped = if s.dropped_frames > 0 {
                    trf!(" · {} perdidos", " · {} dropped", s.dropped_frames)
                } else {
                    String::new()
                };
                // En modo prueba Twitch recibe la emisión pero no la publica.
                let on_air =
                    if dest.test_mode() { tr("Prueba (no público)", "Test (not public)") } else { tr("En vivo", "Live") };
                let live = format!("{on_air} · {} kbps{dropped}", s.kbps);
                match enhanced_state {
                    Some(EnhancedState::Active { summary, warning }) => (
                        format!("{on_air} · Enhanced · {} kbps{dropped}", s.kbps),
                        palette::ok(),
                        Some(match warning {
                            Some(w) => format!("Enhanced Broadcasting: {summary}\n{w}"),
                            None => format!("Enhanced Broadcasting: {summary}"),
                        }),
                    ),
                    Some(EnhancedState::Fallback(reason)) => (
                        live,
                        palette::warn(),
                        Some(trf!(
                            "Enhanced Broadcasting no disponible ({reason}). Twitch recibe la emisión normal.",
                            "Enhanced Broadcasting unavailable ({reason}). Twitch gets the regular stream."
                        )),
                    ),
                    _ => (live, palette::ok(), None),
                }
            }
            Some((_, DestState::Connecting)) if enhanced_state == Some(EnhancedState::Preparing) => {
                (tr("Pidiendo calidades a Twitch…", "Asking Twitch for qualities…").into(), palette::warn(), None)
            }
            Some((_, DestState::Connecting)) => (tr("Conectando…", "Connecting…").into(), palette::warn(), None),
            Some((_, DestState::Reconnecting { attempt, error })) => (
                trf!("Reconectando (intento {attempt})", "Reconnecting (attempt {attempt})"),
                palette::warn(),
                Some(error),
            ),
            Some((_, DestState::Failed(error))) => ("Error".into(), palette::live(), Some(error)),
            Some((_, DestState::Stopped)) => (tr("Detenido", "Stopped").into(), theme.muted_foreground, None),
            None if !dest.is_configured() => {
                (tr("Falta la clave de emisión", "Stream key missing").into(), theme.muted_foreground, None)
            }
            None if hevc_unsupported && dest.enabled => {
                (tr("No admite HEVC: usa H.264", "No HEVC support: use H.264").into(), palette::warn(), None)
            }
            None if let Some(limits) = video_limits && dest.enabled => {
                (trf!("Sólo admite {limits}", "Only takes {limits}"), palette::warn(), None)
            }
            None if over_bitrate && dest.enabled => (
                trf!(
                    "Listo · el directo irá a {} kbps",
                    "Ready · will stream at {} kbps",
                    m.config.stream_bitrate(canvas)
                ),
                palette::warn(),
                None,
            ),
            None if dest.test_mode() && dest.enabled => {
                (tr("Listo · modo prueba", "Ready · test mode").into(), palette::warn(), None)
            }
            None if enhanced && dest.enabled => (
                tr("Listo · Enhanced Broadcasting", "Ready · Enhanced Broadcasting").into(),
                theme.muted_foreground,
                None,
            ),
            None => (
                if dest.enabled { tr("Listo", "Ready") } else { tr("Desactivado", "Disabled") }.into(),
                theme.muted_foreground,
                None,
            ),
        };
        h_flex()
            .id(("dest", ix))
            .h(px(36.))
            .flex_none()
            .px_2()
            .gap_2()
            .rounded(theme.radius)
            .hover(|s| s.bg(palette::row_hover()))
            .when_some(detail, |el, detail| {
                el.tooltip(move |window, cx| Tooltip::new(detail.clone()).build(window, cx))
            })
            .child(
                h_flex()
                    .id(("dest-setup", ix))
                    .debug_selector(move || format!("dest-setup-{ix}"))
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .cursor_pointer()
                    .on_click(on(main, move |m, _: &ClickEvent, window, cx| settings::open_destination(m, id, window, cx)))
                    // Desactivado: logo atenuado y nombre en gris, que se siguen leyendo.
                    .child(
                        div()
                            .flex_none()
                            .when(!dest.enabled, |el| el.opacity(0.4))
                            .child(super::super::platform_logo(dest.platform, theme.muted_foreground)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .truncate()
                                            .when(!dest.enabled, |el| el.text_color(theme.muted_foreground))
                                            .child(dest.name.clone()),
                                    )
                                    .when(canvas == Canvas::Vertical, |el| {
                                        el.child(
                                            div()
                                                .flex_none()
                                                .px_1()
                                                .rounded(px(4.))
                                                .bg(palette::accent())
                                                .text_color(palette::on_selected())
                                                .font_semibold()
                                                .text_xs()
                                                .child("Vertical"),
                                        )
                                    }),
                            )
                            .child(div().text_xs().truncate().text_color(status_color).child(status)),
                    ),
            )
            .child(
                Switch::new(("dest-switch", ix))
                    .small()
                    .checked(dest.enabled)
                    .on_change(on(main, move |m, on: &bool, window, cx| m.set_destination_enabled(id, *on, window, cx))),
            )
    }

    pub(super) fn destinations_panel(&self, m: &MainView, cx: &App) -> Div {
        let main = &self.main;
        let actions = h_flex()
            .child(
                tool("dest-pages", lucide("globe"), tr("Abrir las páginas de los destinos activos", "Open the pages of the active destinations"))
                    .disabled(m.live_pages(cx).is_empty())
                    .on_click(on(main, |m, _: &ClickEvent, window, cx| m.open_live_pages(window, cx))),
            )
            .child(
                tool("dest-config", IconName::Settings2, tr("Configurar destinos", "Set up destinations"))
                    .on_click(on(main, |m, _: &ClickEvent, window, cx| settings::open(m, window, cx))),
            );
        let rows: Vec<_> =
            m.config.destinations.iter().enumerate().map(|(ix, d)| self.destination_row(ix, d, m, cx)).collect();
        panel("Destinos", "Destinations", actions, v_flex().size_full().p_1().pr(SCROLL_GUTTER).overflow_y_scrollbar().children(rows), cx)
    }

    /// `hold`: fracción rellena del botón de emisión, que se mantiene pulsado.
    pub(super) fn controls_panel(&self, m: &MainView, hold: f32, dock: WeakEntity<Dock>, cx: &App) -> Div {
        let main = &self.main;
        let theme = cx.theme();
        let streaming = m.stats.streaming;
        let recording = m.stats.recording;
        let active = m.config.destinations.iter().filter(|d| d.enabled && d.is_configured()).count();
        let stream = hold_button(
            "toggle-stream",
            if streaming { Icon::new(IconName::Square) } else { AppIcon::Radio.icon() },
            if streaming { tr("Detener transmisión", "Stop streaming") } else { tr("Iniciar transmisión", "Start streaming") },
            hold,
            dock,
        );
        // Parar una grabación no necesita confirmación: se detiene al hacer clic.
        let record = Button::new("toggle-record")
            .w_full()
            .icon(if recording { Icon::new(IconName::Square) } else { AppIcon::Record.icon() })
            .label(if recording { tr("Detener grabación", "Stop recording") } else { tr("Iniciar grabación", "Start recording") })
            .font_semibold()
            .map(|b| if recording { b.danger() } else { b.secondary() })
            .on_click(on(main, |m, _: &ClickEvent, window, cx| m.toggle_record(window, cx)));
        let summary = format!(
            "{} · {} kbps · AAC {} kbps",
            if m.config.output.encoder.is_hevc() { "HEVC" } else { "H.264" },
            m.config.output.video_bitrate_kbps,
            m.config.output.audio_bitrate_kbps
        );
        let transition = m.config.transition;
        let transition_label = match transition.kind {
            TransitionKind::Cut => transition.kind.label().to_string(),
            kind => format!("{} · {} ms", kind.label(), transition.duration_ms),
        };
        let replay_seconds = m.config.replay.seconds;
        let replay_length = duration_label(replay_seconds);
        let replay_menu = main.downgrade();
        let weak = main.downgrade();
        let transition_menu = Button::new("transition")
            .ghost()
            .small()
            .w_full()
            .icon(AppIcon::Blend.icon())
            .label(transition_label)
            .dropdown_caret(true)
            .tooltip(tr("Transición al cambiar de escena", "Transition between scenes"))
            .dropdown_menu(move |mut menu, _, _| {
                menu = menu.label(tr("Transición", "Transition"));
                for kind in TransitionKind::ALL {
                    let weak = weak.clone();
                    menu = menu.item(PopupMenuItem::new(kind.label()).checked(kind == transition.kind).on_click(
                        move |_, _, cx| {
                            weak.update(cx, |m, cx| m.set_transition(Some(kind), None, cx)).ok();
                        },
                    ));
                }
                menu = menu.separator().label(tr("Duración", "Duration"));
                for ms in TRANSITION_DURATIONS {
                    let weak = weak.clone();
                    let item = PopupMenuItem::new(format!("{ms} ms"))
                        .checked(ms == transition.duration_ms)
                        .disabled(transition.kind == TransitionKind::Cut)
                        .on_click(move |_, _, cx| {
                            weak.update(cx, |m, cx| m.set_transition(None, Some(ms), cx)).ok();
                        });
                    menu = menu.item(item);
                }
                menu
            });
        let body = v_flex()
            .size_full()
            .p_3()
            .gap_2()
            // El selector sólo existe para localizar el botón en los tests de clic.
            .child(div().w_full().debug_selector(|| "toggle-stream".into()).child(stream))
            .child(
                div()
                    .id("stream-summary")
                    .debug_selector(|| "stream-summary".into())
                    .w_full()
                    .text_center()
                    .text_xs()
                    .text_color(if self.hold_hint || active == 0 { palette::warn() } else { theme.muted_foreground })
                    // Sin destinos no se puede emitir: el aviso lleva a donde se arregla.
                    .when(active == 0 && !self.hold_hint, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.underline())
                            .on_click(on(main, |m, _: &ClickEvent, window, cx| settings::open(m, window, cx)))
                    })
                    .child(match active {
                        _ if self.hold_hint && streaming => tr("Mantén pulsado para detener", "Hold to stop").to_string(),
                        _ if self.hold_hint => tr("Mantén pulsado para iniciar", "Hold to start").to_string(),
                        0 => tr("Configura un destino para emitir", "Set up a destination to stream").to_string(),
                        1 if streaming => tr("Emitiendo a 1 destino", "Streaming to 1 destination").to_string(),
                        n if streaming => trf!("Emitiendo a {n} destinos a la vez", "Streaming to {n} destinations at once"),
                        1 => tr("Emitirás a 1 destino", "You'll stream to 1 destination").to_string(),
                        n => trf!("Emitirás a {n} destinos a la vez", "You'll stream to {n} destinations at once"),
                    }),
            )
            .child(
                Button::new("break")
                    .debug_selector(|| "break".into())
                    .w_full()
                    .small()
                    .icon(if m.tools.on_break.is_some() { AppIcon::Play.icon() } else { AppIcon::Pause.icon() })
                    .label(if m.tools.on_break.is_some() {
                        tr("Volver de la pausa", "Come back")
                    } else {
                        tr("Pausar directo", "Take a break")
                    })
                    .map(|b| if m.tools.on_break.is_some() { b.danger() } else { b.outline() })
                    .tooltip(tr(
                        "Pasa a la escena de descanso y silencia el micro; al volver lo deja todo como estaba",
                        "Switches to the break scene and mutes the mic; coming back puts everything as it was",
                    ))
                    .on_click(on(main, |m, _: &ClickEvent, _, cx| m.toggle_break(cx))),
            )
            .when(streaming, |body| {
                let resync = Button::new("resync-stream")
                    .w_full()
                    .small()
                    .label(tr("Resincronizar audio y vídeo", "Resync audio and video"))
                    .tooltip(tr(
                        "Retoma el directo desde un fotograma clave y realinea el audio",
                        "Restarts the stream from a keyframe and realigns the audio",
                    ))
                    .on_click(on(main, |m, _: &ClickEvent, window, cx| {
                        let message = if m.engine.resync_stream() {
                            tr("Resincronización solicitada", "Resync requested")
                        } else {
                            tr("Esperando a que se conecte un destino", "Waiting for a destination to connect")
                        };
                        window.push_notification(Notification::info(message), cx);
                    }));
                let ready = m.stats.dests.iter().any(|d| d.state == Some(DestState::Live));
                let resync = super::super::white_button(resync, !ready);
                body.child(div().w_full().debug_selector(|| "resync-stream".into()).child(resync))
            })
            .child(div().flex_none().h(px(1.)).w_full().my_0p5().bg(theme.border))
            .child(record)
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        Button::new("record-pause")
                            .debug_selector(|| "record-pause".into())
                            .flex_1()
                            .small()
                            .icon(if m.stats.record_paused { AppIcon::Play.icon() } else { AppIcon::Pause.icon() })
                            .label(if m.stats.record_paused { tr("Reanudar", "Resume") } else { tr("Pausar", "Pause") })
                            .map(|b| if m.stats.record_paused { b.danger() } else { b.outline() })
                            .disabled(!recording)
                            .tooltip(if m.stats.record_paused {
                                tr("Seguir grabando en el mismo vídeo", "Keep recording to the same video")
                            } else {
                                tr(
                                    "Pausar la grabación: al reanudar sigue en el mismo vídeo, sin el corte",
                                    "Pause recording: it resumes in the same video, without the gap",
                                )
                            })
                            .on_click(on(main, |m, _: &ClickEvent, _, cx| m.toggle_record_pause(cx))),
                    )
                    .child(
                        Button::new("replay")
                            .flex_1()
                            .small()
                            // En marcha es una acción que se busca deprisa: en blanco.
                            .map(|b| if m.tools.replaying { b.secondary().font_semibold() } else { b.outline() })
                            .icon(AppIcon::RotateCcw.icon())
                            .label(if m.tools.replaying { tr("Guardar", "Save") } else { tr("Repetición", "Replay") })
                            .tooltip(if m.tools.replaying {
                                trf!("Guarda los últimos {}", "Saves the last {}", replay_length)
                            } else {
                                trf!(
                                    "Activa la repetición instantánea de {} (guarda en memoria lo ya codificado)",
                                    "Turns on the {} instant replay (keeps what's already encoded in memory)",
                                    replay_length
                                )
                            })
                            .on_click(on(main, |m, _: &ClickEvent, _, cx| m.save_replay(cx))),
                    )
                    .child(
                        tool("replay-length", IconName::ChevronDown, tr("Duración de la repetición", "Replay length"))
                            .debug_selector(|| "replay-length".into())
                            .dropdown_menu(move |mut menu, _, _| {
                                menu = menu.label(tr("Guardar los últimos", "Save the last"));
                                let custom = (!REPLAY_SECONDS.contains(&replay_seconds)).then_some(replay_seconds);
                                for seconds in REPLAY_SECONDS.into_iter().chain(custom) {
                                    let weak = replay_menu.clone();
                                    let item = PopupMenuItem::new(duration_label(seconds)).checked(seconds == replay_seconds);
                                    menu = menu.item(item.on_click(move |_, _, cx| {
                                        weak.update(cx, |m, cx| m.set_replay_seconds(seconds, cx)).ok();
                                    }));
                                }
                                menu.separator().item(menu_item(
                                    &replay_menu,
                                    tr("Otra duración…", "Other length…"),
                                    dialogs::replay_length,
                                ))
                            }),
                    )
                    .when(m.tools.replaying, |el| {
                        el.child(
                            tool("replay-stop", IconName::Close, tr("Parar la repetición", "Stop the replay"))
                                .on_click(on(main, |m, _: &ClickEvent, _, cx| m.toggle_replay(cx))),
                        )
                    }),
            )
            .child(div().flex_1())
            .child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .child(div().flex_1().min_w_0().debug_selector(|| "transition".into()).child(transition_menu))
                    .child(
                        Button::new("controls-settings")
                            .ghost()
                            .small()
                            .icon(IconName::Settings)
                            .tooltip(tr("Ajustes", "Settings"))
                            .on_click(on(main, |m, _: &ClickEvent, window, cx| settings::open(m, window, cx))),
                    ),
            )
            .child(div().w_full().text_center().text_xs().text_color(theme.muted_foreground).child(summary))
            // Si la columna es demasiado estrecha y el texto ocupa más líneas, se desplaza en vez de recortarse.
            .overflow_y_scrollbar();
        panel("Controles", "Controls", div(), body, cx)
    }

}

/// Botón que hay que mantener pulsado `HOLD_TO_TOGGLE` (iniciar y detener la
/// emisión, para que no se haga por un clic sin querer). En reposo es rojo
/// sólido; al pulsarlo se oscurece de izquierda a derecha y, si se suelta o
/// se sale de él antes de llenarse, se vacía sin hacer nada.
pub(super) fn hold_button(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    progress: f32,
    dock: WeakEntity<Dock>,
) -> Stateful<Div> {
    let press = {
        let dock = dock.clone();
        move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
            window.prevent_default();
            dock.update(cx, |dock, cx| dock.press_stream(window, cx)).ok();
        }
    };
    let release = move |window: &mut Window, cx: &mut App| {
        dock.update(cx, |dock, cx| dock.release_stream(window, cx)).ok();
    };
    let (on_up, on_up_out, on_leave) = (release.clone(), release.clone(), release);
    div()
        .id(id)
        .relative()
        .w_full()
        .h_9()
        .overflow_hidden()
        .rounded(px(6.))
        .bg(palette::brand())
        .cursor_pointer()
        .hover(|el| el.bg(rgb(0xFF1F2A)))
        .text_base()
        .font_semibold()
        .text_color(gpui_kit::white())
        // GPUI recorta en rectángulo: el relleno redondea sus propias esquinas (por dentro del borde).
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .h_full()
                .w(relative(progress))
                .rounded_l(px(6.))
                .when(progress >= 1., |el| el.rounded_r(px(6.)))
                .bg(palette::brand_pressed()),
        )
        .child(
            h_flex()
                .relative()
                .size_full()
                .px_3()
                .gap_2()
                .justify_center()
                .whitespace_nowrap()
                .child(icon)
                .child(div().min_w_0().text_ellipsis().child(label)),
        )
        .on_mouse_down(MouseButton::Left, press)
        .on_mouse_up(MouseButton::Left, move |_, window, cx| on_up(window, cx))
        .on_mouse_up_out(MouseButton::Left, move |_, window, cx| on_up_out(window, cx))
        .on_hover(move |hovered, window, cx| {
            if !hovered {
                on_leave(window, cx);
            }
        })
}

/// Barra de estado: emisión, grabación, avisos y rendimiento.
pub(super) fn status_bar(main: &Entity<MainView>, cx: &App) -> Div {
    let m = main.read(cx);
    let theme = cx.theme();
    let s = &m.stats;
    let dropped: u64 = s.dests.iter().map(|d| d.dropped_frames).sum();
    let total: u64 = s.dests.iter().map(|d| d.total_frames).sum();
    let dropped_pct = if total > 0 { dropped as f64 * 100. / total as f64 } else { 0. };
    // Desglose por destino para el tooltip.
    let dropped_detail = s
        .dests
        .iter()
        .filter_map(|d| {
            let name = &m.config.destinations.iter().find(|c| c.id == d.id)?.name;
            let pct = if d.total_frames > 0 { d.dropped_frames as f64 * 100. / d.total_frames as f64 } else { 0. };
            Some(format!("{name}: {} / {} ({pct:.1} %)", d.dropped_frames, d.total_frames))
        })
        .chain(
            (s.frames_lagged > 0)
                .then(|| trf!("Por retraso de renderizado: {}", "Due to render lag: {}", s.frames_lagged)),
        )
        .collect::<Vec<_>>()
        .join("\n");
    fn item(icon: Option<Icon>, text: impl IntoElement, color: Hsla) -> Div {
        h_flex()
            .gap_1p5()
            .text_color(color)
            .when_some(icon, |el, icon| el.child(icon.xsmall()))
            .child(text)
    }
    let muted = theme.muted_foreground;
    h_flex()
        .flex_none()
        .h(px(STATUS_HEIGHT))
        // El selector sólo existe para comprobar en los tests que ocupa todo el ancho.
        .debug_selector(|| "status-bar".into())
        .px_3()
        .gap_4()
        .text_xs()
        .font_features(super::super::tabular_figures())
        .border_t_1()
        .border_color(theme.border)
        .bg(theme.title_bar)
        .child(if s.streaming {
            item(Some(AppIcon::Radio.icon()), trf!("EN VIVO {}", "LIVE {}", format_clock(s.stream_secs)), palette::live())
        } else {
            item(Some(AppIcon::Radio.icon()), tr("Sin emisión", "Not streaming"), muted)
        })
        .when(s.recording, |el| {
            let (icon, label, color) = if s.record_paused {
                (AppIcon::Pause, tr("PAUSA", "PAUSED"), palette::warn())
            } else {
                (AppIcon::Record, "REC", palette::live())
            };
            el.child(item(
                Some(icon.icon()),
                steady(
                    format!("{label} {} · {}", format_clock(s.record_secs), format_bytes(s.record_bytes)),
                    "PAUSED 00:00:00 · 000.0 MB",
                ),
                color,
            ))
        })
        .when(m.tools.gaming, |el| {
            el.child(item(Some(lucide("gamepad-2")), tr("Modo juego: preview al mínimo", "Game mode: minimal preview"), muted))
        })
        .when(m.tools.replaying, |el| {
            el.child(item(
                Some(AppIcon::RotateCcw.icon()),
                trf!("Repetición {} s", "Replay {} s", m.engine.replay_seconds().unwrap_or(0).min(m.config.replay.seconds)),
                muted,
            ))
        })
        .when(s.frames_failed > 0, |el| {
            el.child(item(
                Some(Icon::new(IconName::TriangleAlert)),
                trf!("Codificador: {} frames fallidos", "Encoder: {} failed frames", s.frames_failed),
                palette::warn(),
            ))
        })
        .when_some(s.record_error.clone(), |el, error| {
            el.child(item(
                Some(Icon::new(IconName::TriangleAlert)),
                trf!("Grabación: {error}", "Recording: {error}"),
                palette::live(),
            ))
        })
        .child(div().flex_1())
        .children(s.bitrates.iter().filter(|b| b.current < b.target).map(|b| {
            let canvas = if m.config.vertical.enabled { format!(" ({})", b.canvas.label().to_lowercase()) } else { String::new() };
            item(
                Some(Icon::new(IconName::Network)),
                trf!("Bitrate reducido{canvas}: {} / {} kbps", "Reduced bitrate{canvas}: {} / {} kbps", b.current, b.target),
                palette::warn(),
            )
        }))
        // Sólo si se ha perdido alguno: a cero no dice nada.
        .when(dropped > 0, |el| {
            el.child(
                item(
                    Some(Icon::new(IconName::TriangleAlert)),
                    steady(
                        trf!(
                            "Fotogramas perdidos: {dropped} ({dropped_pct:.1} %)",
                            "Dropped frames: {dropped} ({dropped_pct:.1} %)"
                        ),
                        tr("Fotogramas perdidos: 000 (0.0 %)", "Dropped frames: 000 (0.0 %)"),
                    ),
                    if dropped_pct >= 5. { palette::live() } else { palette::warn() },
                )
                .id("dropped-frames")
                .when(!dropped_detail.is_empty(), |el| {
                    el.tooltip(move |window, cx| Tooltip::new(dropped_detail.clone()).build(window, cx))
                }),
            )
        })
        .when(s.streaming, |el| {
            el.child(item(Some(Icon::new(IconName::Network)), steady(format!("{} kbps", s.total_kbps), "00000 kbps"), muted))
        })
        .child(fps_status(main, cx))
        .child(super::super::gpu::status_item(main, cx))
        .child(item(Some(Icon::new(IconName::Cpu)), steady(format!("{:.1} %", s.cpu_percent), "000.0 %"), muted))
        .child(item(Some(Icon::new(IconName::MemoryStick)), steady(format!("{:.0} MB", s.mem_mb), "0000 MB"), muted))
}

/// Fps de la barra de estado: los que da el render y, al hacer clic, un menú
/// para elegir los del lienzo y el modo ahorro del preview.
pub(super) fn fps_status(main: &Entity<MainView>, cx: &App) -> Div {
    let m = main.read(cx);
    let video = m.config.video.clone();
    let live = m.is_live();
    let eco = video.eco_preview && video.fps > 30;
    let tooltip = if eco {
        trf!(
            "Preview en modo ahorro: hasta 30 fps.\nLa emisión y la grabación van a {} fps. Haz clic para cambiarlo.",
            "Eco preview: up to 30 fps.\nThe stream and the recording run at {} fps. Click to change it.",
            video.fps
        )
    } else if live {
        trf!(
            "Lienzo a {} fps. Detén la emisión y la grabación para cambiarlos.",
            "Canvas at {} fps. Stop streaming and recording to change it.",
            video.fps
        )
    } else {
        trf!("Lienzo a {} fps. Haz clic para cambiarlos.", "Canvas at {} fps. Click to change it.", video.fps)
    };
    let weak = main.downgrade();
    let button = Button::new("fps-status")
        .ghost()
        .xsmall()
        .child(steady(format!("{:.0} fps", m.stats.render_fps), "00 fps"))
        .when(eco, |el| el.child(tr("· ahorro", "· eco")))
        .text_color(cx.theme().muted_foreground)
        .tooltip(tooltip)
        // La barra está al pie de la ventana: el menú se abre hacia arriba.
        .dropdown_menu_with_anchor(Anchor::BottomRight, move |mut menu, _, _| {
            menu = menu.label(tr("Fotogramas por segundo", "Frames per second"));
            for fps in FRAME_RATES {
                let weak = weak.clone();
                let item = PopupMenuItem::new(format!("{fps} fps"))
                    .checked(fps == video.fps)
                    .disabled(live)
                    .on_click(move |_, _, cx| {
                        weak.update(cx, |m, cx| m.set_fps(fps, cx)).ok();
                    });
                menu = menu.item(item);
            }
            if live {
                menu = menu.label(tr(
                    "Detén la emisión y la grabación para cambiarlos",
                    "Stop streaming and recording to change it",
                ));
            }
            let weak = weak.clone();
            menu.separator().item(
                PopupMenuItem::new(tr("Preview en modo ahorro (30 fps)", "Eco preview (30 fps)")).checked(video.eco_preview).on_click(
                    move |_, _, cx| {
                        weak.update(cx, |m, cx| m.toggle_eco_preview(cx)).ok();
                    },
                ),
            )
        });
    // El selector sólo existe para localizar el botón en los tests de clic.
    div().debug_selector(|| "fps-status".into()).child(button)
}

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.renders += 1;
        }
        let main = self.main.clone();
        let m = main.read(cx);
        let cx: &App = cx;
        // Sólo cuentan hasta que la columna tiene tamaño propio (primer frame).
        let available = f32::from(window.viewport_size().width) - COLUMN_GAP;
        let widths = Self::initial_widths(&m.config.ui.dock_columns, available);
        v_flex().size_full().child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .px(px(COLUMN_GAP / 2.))
                .py_2()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    h_resizable("dock-columns")
                        .with_state(&self.columns)
                        .with_handle_appearance(divider_handle())
                        .children(self.panels.iter().enumerate().map(|(ix, panel)| {
                            let view = AnyView::from(panel.clone()).cached(StyleRefinement::default().size_full());
                            column(ix, widths[ix], v_flex().size_full().child(view))
                        })),
                ),
        )
    }
}

/// Tramos de la escala de color de `meters::segments` hasta `db`, con opacidad `alpha`.
pub fn meter_scale(db: f32, alpha: f32) -> Div {
    let segments = meters::segments(db);
    let last = segments.len().saturating_sub(1);
    h_flex().size_full().children(segments.into_iter().enumerate().map(|(i, (width, from, to))| {
        div()
            .h_full()
            .w(relative(width))
            .flex_none()
            .when(i == 0, |d| d.rounded_l_full())
            .when(i == last, |d| d.rounded_r_full())
            .bg(meters::segment_fill(from.opacity(alpha), to.opacity(alpha)))
    }))
}

/// Pinta el nivel de cada vúmetro sobre su pista (ver `MeterSlots`), igual que
/// lo haría el panel: la escala de color hasta el nivel si el canal está
/// activo y una barra gris si no. `active`: micro, sistema y máster.
pub(super) fn paint_meter_levels(window: &mut Window, slots: &[Option<(Bounds<Pixels>, Bounds<Pixels>)>; 6], db: [f32; 6], active: [bool; 3], gray: Hsla) {
    // `rounded_full`: radio de la mitad del lado menor.
    let quad = |bounds: Bounds<Pixels>, background: Background, left: bool, right: bool| {
        let r = bounds.size.width.min(bounds.size.height) / 2.;
        let (l, r) = (if left { r } else { px(0.) }, if right { r } else { px(0.) });
        fill(bounds, background).corner_radii(Corners { top_left: l, bottom_left: l, top_right: r, bottom_right: r })
    };
    for (ix, slot) in slots.iter().enumerate() {
        let Some((track, visible)) = *slot else { continue };
        let width = f32::from(track.size.width);
        // La pista recorta su contenido (`overflow_hidden`), igual que la zona visible del panel.
        let mask = ContentMask { bounds: track.intersect(&visible) };
        window.with_content_mask(Some(mask), |window| {
            if !active[ix / 2] {
                let w = width * meters::fraction(db[ix]);
                if w > 0. {
                    let bounds = Bounds { origin: track.origin, size: size(px(w), track.size.height) };
                    window.paint_quad(quad(bounds, gray.into(), true, true));
                }
                return;
            }
            let segments = meters::segments(db[ix]);
            let last = segments.len().saturating_sub(1);
            let mut x = track.origin.x;
            for (i, (fraction, from, to)) in segments.into_iter().enumerate() {
                let w = px(width * fraction);
                let bounds = Bounds { origin: point(x, track.origin.y), size: size(w, track.size.height) };
                window.paint_quad(quad(bounds, meters::segment_fill(from, to), i == 0, i == last));
                x += w;
            }
        });
    }
}
