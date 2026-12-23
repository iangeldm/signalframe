//! Ventana principal: barra superior, preview interactivo y paneles inferiores.
//!
//! El preview vive en su propia vista: sólo ella se repinta a 30/60 fps; el
//! resto de la ventana queda cacheado y no consume CPU mientras no cambie.

use super::clipboard::{self, Clip};
use super::{audio_filters, sounds};
use super::dialogs;
use super::history::{self, History};
use super::{lucide, palette};
use super::settings;
use super::chat::Chat;
use super::live_panel::LivePanel;
use super::meters::{self, Meters};
use super::twitch::Twitch;
use super::update::Updater;
use super::kick::Kick;
use super::youtube::YouTube;
use super::{CopyItem, PasteItem, Redo, Undo};
use super::{
    AppIcon, DeleteSelected, NudgeDown, NudgeLeft, NudgeRight, NudgeUp, OpenSettings, ShowAbout, ToggleRecord,
    ToggleStream, ToggleChatPanel, ChatZoomIn, ChatZoomOut, ChatZoomReset, format_bytes, format_clock, steady,
};
use super::{Scene1, Scene2, Scene3, Scene4, Scene5, Scene6, Scene7, Scene8, Scene9};
use crate::config::{
    AudioInputId, Canvas, Config, Countdown, CountdownState, CountdownStyle, Crop, Destination, MouseAction, MouseBinding, Platform,
    Rect, Scene, Source,
    FRAME_RATES, SourceKind, TRANSITION_DURATIONS, TransitionKind, now_ms,
};
use crate::engine::compositor;
use crate::engine::devices::{self, DeviceInfo, ShareableContent};
use crate::engine::enhanced::EnhancedState;
use crate::engine::{DestState, DestStats, Engine, FrameHealth, Stats};
use crate::i18n::tr;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::resizable::{
    ResizablePanel, ResizablePanelEvent, ResizableState, h_resizable, resizable_panel, resize_handle,
};
use gpui_kit::base::{InteractiveElementExt as _, ResizeHandleRenderer, ResizeHandleState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::*;
use arrayvec::ArrayVec;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

mod dock;
pub mod live_tools;
mod preview;
mod top_bar;

use dock::*;
pub use dock::preflight_problems;
pub use live_tools::combo_name;
use live_tools::{LiveTools, SceneTemplate};
pub use dock::format_count;
pub use dock::meter_scale;
#[cfg(test)]
pub use dock::HOLD_TO_TOGGLE;
use preview::*;
use top_bar::*;
pub use top_bar::caption_buttons;

/// `SIGNALFRAME_DEBUG_UI`: traza ticks y repintados del preview. Se lee una vez
/// (consultar el entorno en cada frame toma un cerrojo global y reserva memoria).
fn debug_ui() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("SIGNALFRAME_DEBUG_UI").is_some());
    *ON
}

/// Altura por defecto del panel inferior (sin la barra de estado).
const DOCK_HEIGHT: f32 = 268.;
const DOCK_MIN_HEIGHT: f32 = 160.;
/// Lo mínimo que se deja al preview al agrandar el panel inferior.
const PREVIEW_MIN_HEIGHT: f32 = 140.;
const STATUS_HEIGHT: f32 = 28.;
/// Pasos del 10 % que puede cambiar la letra del chat.
const CHAT_ZOOM: (i32, i32) = (-3, 10);
pub(crate) const TOP_HEIGHT: f32 = 40.;
const STAGE_PADDING: f32 = 18.;
const HANDLE: f32 = 9.;

// Bordes que mueve un tirador (máscara de bits).
pub(super) const LEFT: u8 = 1;
pub(super) const TOP: u8 = 2;
pub(super) const RIGHT: u8 = 4;
pub(super) const BOTTOM: u8 = 8;

/// Recorte y caja resultantes de arrastrar los bordes `edges` de una fuente de
/// tamaño original `native` un desplazamiento `delta` en píxeles de lienzo.
pub(super) fn drag_crop(edges: u8, delta: (f32, f32), native: (f32, f32), rect: Rect, crop: Crop) -> (Rect, Crop) {
    // El recorte va en píxeles originales: se convierte con la escala de la fuente.
    let (_, scale) = crate::config::contain(rect, crop.visible(native));
    let (ux, uy) = (delta.0 / scale.max(1e-6), delta.1 / scale.max(1e-6));
    let start = crop.clamped(native);
    let mut next = start;
    // Cada borde arrastrado choca contra el opuesto, que no se mueve.
    let room = |fixed: f32, size: f32| (size - fixed - crate::config::MIN_VISIBLE).max(0.);
    if edges & LEFT != 0 {
        next.left = (start.left + ux).clamp(0., room(start.right, native.0));
    }
    if edges & RIGHT != 0 {
        next.right = (start.right - ux).clamp(0., room(start.left, native.0));
    }
    if edges & TOP != 0 {
        next.top = (start.top + uy).clamp(0., room(start.bottom, native.1));
    }
    if edges & BOTTOM != 0 {
        next.bottom = (start.bottom - uy).clamp(0., room(start.top, native.1));
    }
    let next = next.clamped(native);
    (start.recrop_rect(next, rect, native), next)
}

/// Tiradores de la caja de selección: posición y bordes que arrastran.
/// Las esquinas van primero para que ganen si se solapan con un lateral.
fn handles((x, y, w, h): Rect) -> [((f32, f32), u8); 8] {
    [
        ((x, y), LEFT | TOP),
        ((x + w, y), RIGHT | TOP),
        ((x, y + h), LEFT | BOTTOM),
        ((x + w, y + h), RIGHT | BOTTOM),
        ((x + w / 2., y), TOP),
        ((x + w / 2., y + h), BOTTOM),
        ((x, y + h / 2.), LEFT),
        ((x + w, y + h / 2.), RIGHT),
    ]
}

#[derive(Clone, Copy, PartialEq)]
enum DragKind {
    Move,
    /// Escala la fuente desde los bordes indicados.
    Resize(u8),
    /// Recorta la fuente (de tamaño original conocido) por los bordes indicados.
    Crop(u8, (f32, f32)),
}

struct Drag {
    id: u64,
    kind: DragKind,
    start_mouse: (f32, f32),
    start_rect: Rect,
    start_crop: Crop,
    /// Fuente que tapa a la arrastrada en ese punto: si al final fue un clic, se selecciona.
    covered_by: Option<u64>,
}

/// Estado de la aplicación y toda la lógica de edición. No es una vista.
pub struct MainView {
    pub config: Config,
    pub engine: Engine,
    pub selected: Option<u64>,
    pub stats: Stats,
    /// Micrófonos conectados y el predeterminado del sistema (se refrescan cada segundo).
    pub mics: Vec<DeviceInfo>,
    pub default_mic: Option<DeviceInfo>,
    drag: Option<Drag>,
    dirty: bool,
    /// Hay un guardado en segundo plano en curso: el siguiente espera a que
    /// acabe, para que uno antiguo nunca quede escrito encima de otro más nuevo.
    saving: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Micros y predeterminado leídos en segundo plano (ver `tick`), y si hay
    /// una lectura en curso.
    device_probe: std::sync::Arc<parking_lot::Mutex<Option<(Vec<DeviceInfo>, Option<DeviceInfo>)>>>,
    probing: std::sync::Arc<std::sync::atomic::AtomicBool>,
    save_failed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(super) enumerating_devices: bool,
    mic_slider: Entity<SliderState>,
    system_slider: Entity<SliderState>,
    history: History,
    /// Pantallas conectadas en la última comprobación (`sync_displays`).
    displays_seen: Vec<u32>,
    clipboard: Option<Clip>,
    /// Panel con el que se interactuó por última vez: decide qué copia Ctrl+C.
    target: EditTarget,
    /// Cuentas atrás de todas las escenas y si se ven ahora mismo.
    countdowns_shown: HashMap<u64, bool>,
    /// Chat combinado de Twitch y YouTube.
    pub chat: Entity<Chat>,
    /// Sesión de Twitch: inicio de sesión, chat e información del canal.
    pub twitch: Entity<Twitch>,
    /// Sesión de YouTube: inicio de sesión y chat.
    pub youtube: Entity<YouTube>,
    /// Chat de Kick, sólo lectura.
    pub kick: Entity<Kick>,
    /// Versiones nuevas de la app: el botón «Actualizar» de la barra superior.
    pub updater: Entity<Updater>,
    /// Mensaje del chat que se muestra ahora en el directo.
    pub chat_highlight: Option<crate::config::ChatHighlight>,
    /// La ventana del chat, si está abierta (ver `chat_window`).
    pub chat_window: Option<AnyWindowHandle>,
    /// Lienzo que se edita en el preview (ver `editing_canvas`).
    pub editing: Canvas,
    /// Se ve el lienzo vertical aunque esté apagado (ver `toggle_vertical_preview`).
    pub vertical_preview: bool,
    /// Vúmetros del mezclador, para enseñar el nivel también en otros sitios.
    pub meters: Option<Entity<Meters>>,
    /// Espectadores en directo según cada plataforma (`None`: sin dato).
    pub viewers: Viewers,
    /// Se notifica cada segundo (CPU, memoria y fps de la barra de estado). El
    /// resto de vistas sólo se repinta si cambia algo más (ver `tick`).
    pub ticker: Entity<Ticker>,
    /// Se notifica al arrastrar en el preview: sólo cambia el recuadro de la
    /// selección, así que no hace falta reconstruir el resto de la ventana.
    pub preview_signal: Entity<Ticker>,
    /// En directo, cada segundo: reloj, kbps y estado de los destinos. Sólo la
    /// observan las vistas que los muestran; el resto de la ventana no se rehace.
    pub live_signal: Entity<Ticker>,
    /// Al arrastrar el volumen del mezclador: sólo repinta la columna del mezclador.
    pub audio_signal: Entity<Ticker>,
    /// Cuentas atrás en marcha en el último tick: al terminar una cambia su botón.
    running_countdowns: Vec<u64>,
    /// Captura de los botones extra del ratón; se crea al asignar el primero.
    mouse_hook: Option<::platform::input::MouseButtonHook>,
    /// Ajustes → Ratón espera a que se pulse el botón que se va a asignar.
    pub mouse_learning: bool,
    /// Escena en pantalla y la anterior, para «volver a la escena de antes».
    scene_now: u64,
    scene_before: Option<u64>,
    /// Atajos, repetición, pausa, modo juego…
    pub tools: LiveTools,
    _subs: Vec<Subscription>,
}

/// Señal sin estado: de un segundo para la barra de estado o de arrastre para el preview.
pub struct Ticker;

/// Espectadores en directo que informa cada plataforma.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Viewers {
    pub twitch: Option<u64>,
    pub youtube: Option<u64>,
    pub kick: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditTarget {
    Scenes,
    Sources,
}

impl MainView {
    fn new(config: Config, engine: Engine, cx: &mut Context<Self>) -> Self {
        let mic_slider =
            cx.new(|_| SliderState::new().min(0.).max(1.5).step(0.01).default_value(config.audio.mic_volume));
        let system_slider =
            cx.new(|_| SliderState::new().min(0.).max(1.5).step(0.01).default_value(config.audio.system_volume));
        let subs = vec![
            cx.subscribe(&mic_slider, |this: &mut Self, _, ev: &SliderEvent, cx| match ev {
                SliderEvent::Change(v) => {
                    this.config.audio.mic_volume = v.start();
                    this.audio_volume_dragging(cx);
                }
                SliderEvent::Release(v) => {
                    this.config.audio.mic_volume = v.start();
                    this.audio_changed(cx);
                }
            }),
            cx.subscribe(&system_slider, |this: &mut Self, _, ev: &SliderEvent, cx| match ev {
                SliderEvent::Change(v) => {
                    this.config.audio.system_volume = v.start();
                    this.audio_volume_dragging(cx);
                }
                SliderEvent::Release(v) => {
                    this.config.audio.system_volume = v.start();
                    this.audio_changed(cx);
                }
            }),
        ];

        // Estadísticas, dispositivos de audio y guardado (1 Hz). Los vúmetros van aparte (`meters`).
        cx.spawn(async move |this, cx| {
            let mut tick = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                tick += 1;
                if debug_ui() {
                    eprintln!("[ui] tick {tick}");
                }
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        let active_scene = config.active_scene;
        let history = History::new(&config.scenes, config.active_scene);
        let countdowns_shown = countdowns_shown(&config);
        let weak = cx.weak_entity();
        let chat = cx.new(|_| Chat::new(weak.clone(), engine.clone(), &config.ui));
        let twitch = cx.new(|_| Twitch::new(weak.clone(), chat.clone()));
        let youtube = cx.new(|_| YouTube::new(weak.clone(), chat.clone()));
        let kick = cx.new(|_| Kick::new(weak.clone(), chat.clone()));
        let updater = cx.new(|_| Updater::new(config.check_updates, weak));
        let ticker = cx.new(|_| Ticker);
        let preview_signal = cx.new(|_| Ticker);
        let live_signal = cx.new(|_| Ticker);
        let audio_signal = cx.new(|_| Ticker);
        let mut this = Self {
            config,
            engine,
            selected: None,
            stats: Stats::default(),
            mics: devices::list_microphones(),
            default_mic: devices::default_microphone(),
            drag: None,
            dirty: false,
            saving: Default::default(),
            device_probe: Default::default(),
            probing: Default::default(),
            save_failed: Default::default(),
            enumerating_devices: false,
            mic_slider,
            system_slider,
            history,
            displays_seen: Vec::new(),
            clipboard: None,
            target: EditTarget::Sources,
            countdowns_shown,
            chat,
            twitch,
            youtube,
            kick,
            updater,
            chat_highlight: None,
            chat_window: None,
            editing: Canvas::Main,
            vertical_preview: false,
            meters: None,
            viewers: Viewers::default(),
            ticker,
            preview_signal,
            live_signal,
            audio_signal,
            running_countdowns: Vec::new(),
            mouse_hook: None,
            mouse_learning: false,
            scene_now: active_scene,
            scene_before: None,
            tools: LiveTools::default(),
            _subs: subs,
        };
        this.engine.set_preview_canvases(this.shown_canvases());
        this.apply_mouse_buttons(cx);
        this.apply_hotkeys(cx);
        this.sync_extra_sliders(cx);
        this
    }

    pub(super) fn tick(&mut self, cx: &mut Context<Self>) {
        self.sync_displays(cx);
        let stats = self.engine.stats();
        // Los dispositivos se consultan en segundo plano: AVFoundation puede
        // tardar mientras se conecta uno (Bluetooth, USB) y aquí congelaría la
        // ventana. Lo leído llega en el siguiente tick.
        let probed = self.device_probe.lock().take();
        let (mics, default_mic) = probed.unwrap_or_else(|| (self.mics.clone(), self.default_mic.clone()));
        if !self.probing.swap(true, std::sync::atomic::Ordering::AcqRel) {
            let (engine, slot, probing) = (self.engine.clone(), self.device_probe.clone(), self.probing.clone());
            cx.background_spawn(async move {
                ::platform::autoreleasepool(|_| {
                    // Sigue al micro elegido cuando se enchufa y vuelve al predeterminado si se desenchufa.
                    engine.check_audio_devices();
                    *slot.lock() = Some((devices::list_microphones(), devices::default_microphone()));
                });
                probing.store(false, std::sync::atomic::Ordering::Release);
            })
            .detach();
        }
        let running = self.running_countdowns();
        // En directo cambian cada segundo el reloj, los kbps y el estado de los
        // destinos: sólo se rehacen las vistas que los muestran (`live_signal`).
        // La barra de estado (CPU, memoria, fps) sigue a `ticker`. El resto de
        // la ventana sólo al empezar o terminar el directo o si cambia otra cosa.
        let tools_changed = self.tick_tools(cx);
        let live = stats.streaming || stats.recording || self.stats.streaming || self.stats.recording;
        let changed = tools_changed
            || stats.streaming != self.stats.streaming
            || stats.recording != self.stats.recording
            || stats.record_paused != self.stats.record_paused
            || stats.frames_failed != self.stats.frames_failed
            || mics != self.mics
            || default_mic != self.default_mic
            || running != self.running_countdowns;
        self.stats = stats;
        self.mics = mics;
        self.default_mic = default_mic;
        self.running_countdowns = running;
        if self.save_failed.swap(false, std::sync::atomic::Ordering::AcqRel) {
            self.dirty = true;
        }
        if self.dirty && !self.saving.swap(true, std::sync::atomic::Ordering::AcqRel) {
            self.dirty = false;
            let config = self.config.clone();
            let seq = crate::config::next_save_seq();
            let saving = self.saving.clone();
            let save_failed = self.save_failed.clone();
            cx.background_spawn(async move {
                if let Err(e) = config.save_seq(seq) {
                    log::warn!("No se pudo guardar la configuración: {e}");
                    save_failed.store(true, std::sync::atomic::Ordering::Release);
                }
                saving.store(false, std::sync::atomic::Ordering::Release);
            })
            .detach();
        }
        if changed {
            cx.notify();
        } else if live {
            self.live_signal.update(cx, |_, cx| cx.notify());
        }
        self.ticker.update(cx, |_, cx| cx.notify());
    }

    /// Ids de las cuentas atrás que siguen en marcha (en todas las escenas).
    fn running_countdowns(&self) -> Vec<u64> {
        let now = now_ms();
        self.config
            .scenes
            .iter()
            .flat_map(|scene| &scene.sources)
            .filter(|s| matches!(&s.kind, SourceKind::Countdown(c) if c.is_running(now)))
            .map(|s| s.id)
            .collect()
    }

    /// Tamaño del lienzo que se edita.
    pub fn canvas(&self) -> (u32, u32) {
        self.config.canvas_size(self.editing_canvas())
    }

    /// Lienzo que se edita: uno de los que se ven en el preview.
    pub fn editing_canvas(&self) -> Canvas {
        let shown = self.shown_canvases();
        if shown.contains(&self.editing) { self.editing } else { shown[0] }
    }

    /// Hay lienzo vertical: activado en Ajustes o sólo para verlo.
    pub fn has_vertical(&self) -> bool {
        self.config.vertical.enabled || self.vertical_preview
    }

    /// Lienzos que se ven en el preview, en orden: el vertical sólo si lo hay,
    /// y nunca ninguno.
    pub fn shown_canvases(&self) -> &'static [Canvas] {
        let hidden = &self.config.ui.hidden_canvases;
        if !self.has_vertical() {
            return &[Canvas::Main];
        }
        match (hidden.contains(&Canvas::Main), hidden.contains(&Canvas::Vertical)) {
            (true, false) => &[Canvas::Vertical],
            (false, true) => &[Canvas::Main],
            _ => &Canvas::ALL,
        }
    }

    /// Lienzos visibles con su tamaño, tal como los reparte el preview.
    fn shown_canvas_sizes(&self) -> ArrayVec<(Canvas, (u32, u32)), 2> {
        self.shown_canvases().iter().map(|&c| (c, self.config.canvas_size(c))).collect()
    }

    /// Cambia el lienzo que se edita (sólo entre los que se ven).
    pub fn set_editing(&mut self, canvas: Canvas, cx: &mut Context<Self>) {
        if self.editing_canvas() != canvas && self.shown_canvases().contains(&canvas) {
            self.editing = canvas;
            self.drag = None;
            cx.notify();
        }
    }

    /// Muestra u oculta un lienzo en el preview. Siempre queda al menos uno y
    /// el que se muestra pasa a ser el que se edita.
    pub fn toggle_canvas_shown(&mut self, canvas: Canvas, cx: &mut Context<Self>) {
        if !self.has_vertical() {
            return;
        }
        let shown = self.shown_canvases();
        let hidden = &mut self.config.ui.hidden_canvases;
        if shown.contains(&canvas) {
            if shown.len() == 1 {
                return;
            }
            hidden.push(canvas);
        } else {
            hidden.retain(|c| *c != canvas);
            self.editing = canvas;
        }
        self.drag = None;
        self.engine.set_preview_canvases(self.shown_canvases());
        self.settings_changed(cx);
    }

    /// Tras cambiar los ajustes del lienzo vertical: da posición vertical a las
    /// fuentes que no la tengan y avisa al motor.
    pub fn vertical_changed(&mut self, cx: &mut Context<Self>) {
        let vertical = &self.config.vertical;
        self.engine.set_vertical(self.has_vertical().then_some((vertical.width, vertical.height)));
        if self.has_vertical() {
            self.config.fill_vertical_layouts();
            self.engine.set_scene(self.config.active_scene());
        }
        self.engine.set_preview_canvases(self.shown_canvases());
        self.refresh_chat_feed(cx);
        self.drag = None;
        self.dirty = true;
        cx.notify();
    }

    /// Enseña u oculta el lienzo vertical sin activarlo: se puede ver y colocar,
    /// pero no se emite ni cambian los destinos. No se recuerda entre sesiones.
    pub fn toggle_vertical_preview(&mut self, cx: &mut Context<Self>) {
        if self.config.vertical.enabled {
            return;
        }
        self.vertical_preview = !self.vertical_preview;
        if self.vertical_preview {
            self.config.ui.hidden_canvases.clear();
            self.editing = Canvas::Vertical;
        }
        self.vertical_changed(cx);
    }

    /// Enciende o apaga el lienzo vertical. Al encenderlo, Instagram y TikTok
    /// pasan a él; al apagarlo, se desactivan los destinos que sólo tienen
    /// sentido en vertical (como una segunda señal de YouTube).
    pub fn set_vertical_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.vertical.enabled = on;
        self.vertical_preview = false;
        for dest in self.config.destinations.iter_mut() {
            if on && dest.platform.is_vertical() {
                dest.canvas = Canvas::Vertical;
            }
            if !on && dest.needs_vertical() {
                dest.enabled = false;
            }
        }
        self.vertical_changed(cx);
    }

    /// Activa o desactiva un destino, también en pleno directo: se suma al
    /// momento y, para quitarlo, se pide confirmación. Un destino del lienzo
    /// vertical enciende ese lienzo.
    pub fn set_destination_enabled(&mut self, id: u64, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dest) = self.config.destinations.iter().find(|d| d.id == id).cloned() else { return };
        let streaming = self.engine.is_streaming();
        if on {
            if !dest.is_configured() {
                // Sin clave no se puede activar: se abre su configuración, desplegada.
                settings::open_destination(self, id, window, cx);
                return;
            }
            if dest.needs_vertical() && !self.config.vertical.enabled {
                self.set_vertical_enabled(true, cx);
            }
            self.set_dest_flag(id, true);
            if streaming && let Err(error) = self.engine.add_destination(&dest, &self.config) {
                self.set_dest_flag(id, false);
                window.push_notification(
                    Notification::error(format!("{error:#}"))
                        .title(trf!("No se pudo emitir a {}", "Couldn't stream to {}", dest.name)),
                    cx,
                );
            }
            self.stats = self.engine.stats();
            self.settings_changed(cx);
            return;
        }
        let sending: Vec<u64> = if streaming { self.engine.stats().dests.iter().map(|d| d.id).collect() } else { Vec::new() };
        if !sending.contains(&id) {
            self.set_dest_flag(id, false);
            self.settings_changed(cx);
            return;
        }
        let last = sending.iter().all(|other| *other == id);
        let (title, detail, confirm) = if last {
            (
                tr("¿Detener la transmisión?", "Stop streaming?").to_string(),
                trf!("{} es el único destino en directo.", "{} is the only live destination.", dest.name),
                tr("Detener", "Stop"),
            )
        } else {
            (
                trf!("¿Dejar de emitir a {}?", "Stop streaming to {}?", dest.name),
                tr("El resto de destinos sigue en directo.", "The other destinations stay live.").to_string(),
                tr("Dejar de emitir", "Stop streaming"),
            )
        };
        let answer =
            window.prompt(PromptLevel::Warning, &title, Some(&detail), &[confirm, tr("Cancelar", "Cancel")], cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            this.update_in(cx, |m, window, cx| {
                m.set_dest_flag(id, false);
                if last && m.engine.is_streaming() {
                    m.toggle_stream(window, cx);
                } else {
                    m.engine.remove_destination(id);
                    m.stats = m.engine.stats();
                }
                m.settings_changed(cx);
            })
            .ok();
        })
        .detach();
    }

    fn set_dest_flag(&mut self, id: u64, enabled: bool) {
        if let Some(dest) = self.config.destinations.iter_mut().find(|d| d.id == id) {
            dest.enabled = enabled && dest.is_configured();
        }
    }

    pub fn set_transition(&mut self, kind: Option<TransitionKind>, duration_ms: Option<u32>, cx: &mut Context<Self>) {
        if let Some(kind) = kind {
            self.config.transition.kind = kind;
        }
        if let Some(ms) = duration_ms {
            self.config.transition.duration_ms = ms;
        }
        self.engine.set_transition(self.config.transition);
        self.dirty = true;
        cx.notify();
    }

    pub fn set_viewers(&mut self, platform: Platform, count: Option<u64>, cx: &mut Context<Self>) {
        let slot = match platform {
            Platform::Twitch => &mut self.viewers.twitch,
            Platform::YouTube => &mut self.viewers.youtube,
            Platform::Kick => &mut self.viewers.kick,
            _ => return,
        };
        if *slot != count {
            *slot = count;
            cx.notify();
        }
    }

    pub fn is_live(&self) -> bool {
        // La repetición también codifica: mientras corre no se cambia el tamaño del lienzo.
        self.engine.is_streaming() || self.engine.is_recording() || self.engine.is_replaying()
    }

    pub fn has_chat_accounts(&self) -> bool {
        self.config.twitch.is_some()
            || self.config.youtube.is_some()
            || !self.config.twitch_chat_channel.is_empty()
            || !self.config.kick_chat_channel.is_empty()
    }

    pub fn toggle_chat_panel(&mut self, cx: &mut Context<Self>) {
        // Con el chat en su ventana, el botón la trae delante.
        if self.chat_window.is_some() {
            self.open_chat_window(cx);
        } else if self.has_chat_accounts() {
            self.config.ui.twitch_panel = !self.config.ui.twitch_panel;
            self.settings_changed(cx);
        }
    }

    /// Pasa el panel del chat al otro lado del preview.
    pub fn move_chat_panel(&mut self, cx: &mut Context<Self>) {
        self.config.ui.chat_left = !self.config.ui.chat_left;
        self.settings_changed(cx);
    }

    /// Agranda (o reduce) la letra del chat.
    pub fn zoom_chat(&mut self, steps: i32, cx: &mut Context<Self>) {
        self.config.ui.chat_zoom = (self.config.ui.chat_zoom + steps).clamp(CHAT_ZOOM.0, CHAT_ZOOM.1);
        self.chat_look_changed(cx);
    }

    /// Tras cambiar el aspecto del chat en `config.ui`.
    pub fn chat_look_changed(&mut self, cx: &mut Context<Self>) {
        self.chat.update(cx, |c, cx| c.set_look(&self.config.ui, cx));
        self.settings_changed(cx);
    }

    /// Antes de emitir o grabar: el mensaje de ejemplo no debe salir.
    pub fn hide_chat_sample(&mut self, cx: &mut Context<Self>) {
        if self.chat.read(cx).showing_sample() {
            self.show_chat_highlight(None, cx);
            let chat = self.chat.clone();
            cx.defer(move |cx| chat.update(cx, |c, cx| c.hide_on_stream(cx)));
        }
    }

    /// Segundos que se ve un mensaje según la fuente «Chat individual» de la escena (0: hasta quitarlo).
    pub fn chat_hide_secs(&self) -> u32 {
        let mut sources = self.config.active_scene().sources.iter();
        sources.find_map(|s| if let SourceKind::Chat(style) = &s.kind { Some(style.hide_secs) } else { None }).unwrap_or(0)
    }

    /// Muestra (o quita) un mensaje del chat en el directo. Si la escena activa
    /// no tiene fuente «Chat individual», se añade una abajo a la izquierda.
    pub fn show_chat_highlight(&mut self, highlight: Option<crate::config::ChatHighlight>, cx: &mut Context<Self>) {
        self.engine.set_chat_highlight(highlight.clone());
        let missing =
            highlight.is_some() && !self.config.active_scene().sources.iter().any(|s| matches!(s.kind, SourceKind::Chat(_)));
        self.chat_highlight = highlight;
        if missing {
            let selected = self.selected;
            self.add_source(tr("Chat individual", "Chat message").into(), SourceKind::Chat(Default::default()), cx);
            // Que aparezca no debe quitar la selección con la que se estaba trabajando.
            self.selected = selected;
        }
        cx.notify();
    }

    // ----- cambios -----

    // La escena puede cambiar dentro de una actualización del propio chat.
    fn refresh_chat_feed(&self, cx: &mut Context<Self>) {
        let chat = self.chat.downgrade();
        cx.defer(move |cx| {
            chat.update(cx, |chat, _| chat.update_feeds()).ok();
        });
    }

    /// Tras modificar la escena activa: actualiza el motor, lo apunta en el
    /// historial de deshacer y marca para guardar.
    pub fn scene_changed(&mut self, cx: &mut Context<Self>) {
        self.note_scene_switch();
        self.countdowns_on_shown();
        // Una fuente nueva, o un paso deshecho de antes de haber lienzo
        // vertical, no tiene posición en él.
        if self.has_vertical() {
            self.config.fill_vertical_layouts();
        }
        self.history.record(&self.config.scenes, self.config.active_scene, true);
        self.engine.set_scenes(&self.config.scenes);
        self.engine.set_scene(self.config.active_scene());
        self.refresh_chat_feed(cx);
        self.dirty = true;
        cx.notify();
    }

    /// Al cambiar las pantallas conectadas, pone al día las capturas: macOS da
    /// otro id a la que se apaga y vuelve, y se reconoce por su UUID. Las de
    /// antes, sin UUID, lo toman de la pantalla que tienen si está conectada.
    /// No es una edición: no deja paso de deshacer.
    fn sync_displays(&mut self, cx: &mut Context<Self>) {
        let ids = ::platform::draw::active_displays();
        if ids == self.displays_seen {
            return;
        }
        let displays: Vec<(u32, String)> = ids.iter().map(|&id| (id, ::platform::draw::display_uuid(id))).collect();
        self.displays_seen = ids;
        let mut changed = false;
        for source in self.config.scenes.iter_mut().flat_map(|s| &mut s.sources) {
            changed |= source.sync_display(&displays);
        }
        if !changed {
            return;
        }
        self.history.patch(|source| source.sync_display(&displays));
        self.engine.set_scenes(&self.config.scenes);
        self.engine.set_scene(self.config.active_scene());
        self.dirty = true;
        cx.notify();
    }

    // ----- deshacer, rehacer, copiar y pegar -----

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        // Lo que aún no se hubiera registrado (p. ej. un arrastre a medias) es el último paso.
        self.history.record(&self.config.scenes, self.config.active_scene, false);
        if let Some(step) = self.history.undo() {
            self.restore(step, cx);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        self.history.record(&self.config.scenes, self.config.active_scene, false);
        if let Some(step) = self.history.redo() {
            self.restore(step, cx);
        }
    }

    fn restore(&mut self, step: history::Step, cx: &mut Context<Self>) {
        let mut scenes = step.scenes;
        history::keep_countdown_state(&mut scenes, &self.config.scenes);
        let prev = std::mem::replace(&mut self.config.scenes, scenes);
        let current = (self.config.active_scene, self.selected);
        (self.config.active_scene, self.selected) =
            history::focus_after(&prev, &self.config.scenes, current, step.active_scene);
        self.scene_changed(cx);
    }

    pub fn has_clip(&self) -> bool {
        self.clipboard.is_some()
    }

    /// Ctrl+C: la fuente seleccionada si se estaba trabajando con fuentes; si no, la escena activa.
    fn copy_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.selected.filter(|_| self.target == EditTarget::Sources) {
            Some(id) => self.copy_source(id, window, cx),
            None => self.copy_scene(self.config.active_scene, window, cx),
        }
    }

    pub fn copy_scene(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scene) = self.config.scenes.iter().find(|s| s.id == id) else { return };
        self.set_clip(Clip::Scene(scene.clone()), window, cx);
    }

    pub fn copy_source(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        // La fuente completa, con su posición en cada lienzo.
        let Some(source) = self.config.active_scene().sources.iter().find(|s| s.id == id) else { return };
        self.set_clip(Clip::Source(source.clone()), window, cx);
    }

    fn set_clip(&mut self, clip: Clip, window: &mut Window, cx: &mut Context<Self>) {
        window.push_notification(Notification::info(trf!("{} copiada", "{} copied", clip.label())), cx);
        self.clipboard = Some(clip);
        cx.notify();
    }

    /// Ctrl+V: una escena se pega tras la activa; una fuente, encima de todo en la escena activa.
    pub fn paste(&mut self, cx: &mut Context<Self>) {
        match self.clipboard.clone() {
            Some(Clip::Scene(scene)) => self.paste_scene(&scene, cx),
            Some(Clip::Source(source)) => self.paste_source(&source, cx),
            None => {}
        }
    }

    fn paste_scene(&mut self, scene: &Scene, cx: &mut Context<Self>) {
        let copy = clipboard::scene_for(&self.config.scenes, scene);
        let at = self.config.scenes.iter().position(|s| s.id == self.config.active_scene).map_or(0, |ix| ix + 1);
        self.config.active_scene = copy.id;
        self.config.scenes.insert(at.min(self.config.scenes.len()), copy);
        self.selected = None;
        self.target = EditTarget::Scenes;
        self.scene_changed(cx);
    }

    fn paste_source(&mut self, source: &Source, cx: &mut Context<Self>) {
        let copy = clipboard::source_for(self.config.active_scene(), source);
        self.selected = Some(copy.id);
        self.config.active_scene_mut().sources.push(copy);
        self.target = EditTarget::Sources;
        self.scene_changed(cx);
    }

    /// Clic en una fila de escena: la activa y hace que Ctrl+C copie escenas.
    fn focus_scene(&mut self, id: u64, cx: &mut Context<Self>) {
        self.target = EditTarget::Scenes;
        self.select_scene(id, cx);
        cx.notify();
    }

    /// Clic en una fila de fuente: la selecciona y hace que Ctrl+C copie fuentes.
    fn focus_source(&mut self, id: u64, cx: &mut Context<Self>) {
        self.target = EditTarget::Sources;
        self.selected = Some(id);
        cx.notify();
    }

    pub fn audio_changed(&mut self, cx: &mut Context<Self>) {
        self.engine.apply_audio(&self.config.audio);
        self.dirty = true;
        cx.notify();
    }

    /// `replace_config` con una copia antes de la actual. Con `accounts`, si no hay
    /// una cuenta conectada se abre la que traiga `config`.
    pub fn swap_config(&mut self, config: Config, accounts: bool, window: &mut Window, cx: &mut Context<Self>) -> anyhow::Result<()> {
        if self.is_live() {
            anyhow::bail!(tr(
                "Detén la emisión, la grabación y la repetición antes.",
                "Stop streaming, recording and the replay first.",
            ));
        }
        self.config.save()?;
        let path = Config::path();
        std::fs::copy(&path, path.with_extension(format!("json.backup-{}", crate::config::now_ms() / 1000)))?;
        let (twitch, youtube) = (config.twitch.clone().filter(|_| accounts), config.youtube.clone().filter(|_| accounts));
        self.replace_config(config, window, cx);
        let new_twitch = self.config.twitch.is_none();
        let new_youtube = self.config.youtube.is_none() && youtube.is_some();
        if new_twitch {
            self.config.twitch = twitch;
        }
        if new_youtube {
            self.config.youtube = youtube;
        }
        // Las sesiones leen esta vista: se abren al acabar.
        let (main, handle) = (cx.entity(), window.window_handle());
        cx.defer(move |cx| {
            let m = main.read(cx);
            let (twitch, youtube, kick) = (m.twitch.clone(), m.youtube.clone(), m.kick.clone());
            let (user, channel, slug) = (m.config.twitch.clone(), m.config.youtube.clone(), m.config.kick_chat_channel.clone());
            if new_twitch {
                twitch.update(cx, |t, cx| t.start(user, handle, cx));
            }
            if new_youtube {
                youtube.update(cx, |y, cx| y.start(channel, handle, cx));
            }
            kick.update(cx, |k, cx| k.read_channel(&slug, cx));
        });
        Ok(())
    }

    /// Sustituye toda la configuración (copia restaurada, importada de OBS). Las
    /// cuentas conectadas siguen siendo las de ahora. No en directo.
    pub fn replace_config(&mut self, mut config: Config, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_live() {
            return;
        }
        config.twitch = self.config.twitch.take();
        config.youtube = self.config.youtube.take();
        config.normalize();
        let volumes = [(&self.mic_slider, config.audio.mic_volume), (&self.system_slider, config.audio.system_volume)];
        for (slider, volume) in volumes {
            slider.update(cx, |s, cx| s.set_value(volume, window, cx));
        }
        self.config = config;
        crate::twitch::set_client_id(&self.config.twitch_client_id);
        self.tools.on_break = None;
        self.tools.extra_sliders.clear();
        self.selected = None;
        self.drag = None;
        self.history = History::new(&self.config.scenes, self.config.active_scene);
        self.set_language(self.config.ui.language, cx);
        self.apply_mouse_buttons(cx);
        self.apply_hotkeys(cx);
        self.set_transition(None, None, cx);
        self.video_changed(cx);
        self.vertical_changed(cx);
        self.extras_changed(cx);
        self.scene_changed(cx);
    }

    fn audio_volume_dragging(&mut self, cx: &mut Context<Self>) {
        self.engine.apply_audio(&self.config.audio);
        self.dirty = true;
        self.audio_signal.update(cx, |_, cx| cx.notify());
    }

    pub fn video_changed(&mut self, cx: &mut Context<Self>) {
        self.engine.set_video(&self.config.video);
        self.dirty = true;
        cx.notify();
    }

    /// Cambia los fps del lienzo. Como en Ajustes → Vídeo, no mientras se
    /// emite o se graba: el motor no los aplicaría y la configuración mentiría.
    pub fn set_fps(&mut self, fps: u32, cx: &mut Context<Self>) {
        if self.is_live() || self.config.video.fps == fps {
            return;
        }
        self.config.video.fps = fps;
        self.video_changed(cx);
    }

    pub fn toggle_eco_preview(&mut self, cx: &mut Context<Self>) {
        self.config.video.eco_preview = !self.config.video.eco_preview;
        self.video_changed(cx);
    }

    pub fn settings_changed(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        cx.notify();
    }

    pub fn save_now(&mut self) {
        self.dirty = false;
        if let Err(e) = self.config.save() {
            log::warn!("No se pudo guardar la configuración: {e}");
        }
    }

    // ----- escenas -----

    pub fn select_scene(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.config.active_scene != id {
            self.config.active_scene = id;
            self.selected = None;
            self.scene_changed(cx);
        }
    }

    /// La siguiente de la lista (o la anterior, con `step` -1), dando la vuelta.
    pub(super) fn step_scene(&mut self, step: isize, cx: &mut Context<Self>) {
        let scenes = &self.config.scenes;
        let current = scenes.iter().position(|s| s.id == self.config.active_scene);
        if let Some(i) = current {
            let next = (i as isize + step).rem_euclid(scenes.len() as isize) as usize;
            self.select_scene(scenes[next].id, cx);
        }
    }

    /// Apunta qué escena había antes si la activa ha cambiado (por cualquier
    /// camino: clic, atajo, deshacer, borrar…).
    fn note_scene_switch(&mut self) {
        if self.config.active_scene != self.scene_now {
            self.scene_before = Some(self.scene_now);
            self.scene_now = self.config.active_scene;
        }
    }

    /// Vuelve a la escena que estaba antes; otra vez, a la de ahora.
    pub(super) fn last_scene(&mut self, cx: &mut Context<Self>) {
        self.note_scene_switch();
        let before = self.scene_before.filter(|id| self.config.scenes.iter().any(|s| s.id == *id));
        if let Some(id) = before {
            self.select_scene(id, cx);
        }
    }

    /// Inicia las cuentas atrás de la escena activa o, si alguna corre, las pausa.
    fn toggle_countdowns(&mut self, cx: &mut Context<Self>) {
        let now = now_ms();
        let countdowns: Vec<(u64, bool)> = self
            .config
            .active_scene()
            .sources
            .iter()
            .filter_map(|s| match &s.kind {
                SourceKind::Countdown(c) => Some((s.id, c.is_running(now))),
                _ => None,
            })
            .collect();
        let pause = countdowns.iter().any(|(_, running)| *running);
        for (id, running) in countdowns {
            if running == pause {
                self.edit_countdown(id, |c| c.toggle(now), cx);
            }
        }
    }

    pub fn run_mouse_action(&mut self, action: MouseAction, cx: &mut Context<Self>) {
        match action {
            MouseAction::NextScene => self.step_scene(1, cx),
            MouseAction::PreviousScene => self.step_scene(-1, cx),
            MouseAction::LastScene => self.last_scene(cx),
            MouseAction::Scene(id) => {
                if self.config.scenes.iter().any(|s| s.id == id) {
                    self.select_scene(id, cx);
                }
            }
            MouseAction::ToggleMic => {
                self.config.audio.mic_muted = !self.config.audio.mic_muted;
                self.audio_changed(cx);
            }
            MouseAction::ToggleSystemAudio => {
                self.config.audio.system_muted = !self.config.audio.system_muted;
                self.audio_changed(cx);
            }
            MouseAction::ToggleCountdowns => self.toggle_countdowns(cx),
            MouseAction::ClearChatHighlight => {
                // El chat también lo olvida, y avisa a esta vista: por eso va aparte.
                let chat = self.chat.clone();
                cx.defer(move |cx| chat.update(cx, |c, cx| c.hide_on_stream(cx)));
            }
            MouseAction::ToggleStream => self.in_window(cx, |m, window, cx| m.toggle_stream(window, cx)),
            MouseAction::ToggleRecord => self.in_window(cx, |m, window, cx| m.toggle_record(window, cx)),
            MouseAction::ToggleRecordPause => self.toggle_record_pause(cx),
            MouseAction::SaveReplay => self.save_replay(cx),
            MouseAction::ToggleBreak => self.toggle_break(cx),
            MouseAction::StreamMarker => {
                let twitch = self.twitch.clone();
                cx.defer(move |cx| twitch.update(cx, |t, cx| t.mark_stream(cx)));
            }
            MouseAction::PlaySound(id) => self.play_sound(id, cx),
            MouseAction::StopSounds => self.stop_sounds(None, cx),
            // Necesita saber cuándo se suelta: lo lleva `on_hotkey`.
            MouseAction::PushToTalk => {}
        }
    }

    /// Pulsación de un botón extra del ratón (llega del hilo del event tap).
    pub(super) fn mouse_button_pressed(&mut self, button: i64, cx: &mut Context<Self>) {
        if self.mouse_learning {
            self.mouse_learning = false;
            if !self.config.mouse_buttons.iter().any(|b| b.button == button) {
                self.config.mouse_buttons.push(MouseBinding { button, action: MouseAction::NextScene });
            }
            self.apply_mouse_buttons(cx);
            self.settings_changed(cx);
            return;
        }
        if let Some(binding) = self.config.mouse_buttons.iter().find(|b| b.button == button).copied() {
            self.run_mouse_action(binding.action, cx);
        }
    }

    /// Ajustes → Ratón: el siguiente botón extra que se pulse se asigna.
    pub fn learn_mouse_button(&mut self, on: bool, cx: &mut Context<Self>) {
        self.mouse_learning = on;
        self.apply_mouse_buttons(cx);
        cx.notify();
    }

    /// Cambia el idioma de la interfaz: menús y ventanas salen ya en el nuevo.
    pub fn set_language(&mut self, language: crate::i18n::Language, cx: &mut Context<Self>) {
        self.config.ui.language = language;
        crate::i18n::apply(language);
        super::set_menus(cx);
        self.settings_changed(cx);
        cx.refresh_windows();
    }

    /// Ajustes → General: buscar versiones nuevas de la app.
    pub fn set_check_updates(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.check_updates = on;
        self.updater.update(cx, |u, cx| u.set_auto(on, cx));
        self.settings_changed(cx);
    }

    pub fn set_mouse_action(&mut self, button: i64, action: MouseAction, cx: &mut Context<Self>) {
        if let Some(binding) = self.config.mouse_buttons.iter_mut().find(|b| b.button == button) {
            binding.action = action;
            self.settings_changed(cx);
        }
    }

    pub fn remove_mouse_button(&mut self, button: i64, cx: &mut Context<Self>) {
        self.config.mouse_buttons.retain(|b| b.button != button);
        self.apply_mouse_buttons(cx);
        self.settings_changed(cx);
    }

    /// El tap se crea al asignar el primer botón (y entonces macOS pide el
    /// permiso de Accesibilidad); después sólo cambia qué botones captura.
    pub(super) fn apply_mouse_buttons(&mut self, cx: &mut Context<Self>) {
        let wanted = self.mouse_learning || !self.config.mouse_buttons.is_empty();
        // En los tests no se toca el ratón del sistema.
        if self.mouse_hook.is_none() && wanted && !cfg!(test) {
            let (tx, rx) = async_channel::unbounded::<i64>();
            self.mouse_hook = Some(::platform::input::MouseButtonHook::start(move |button| {
                let _ = tx.try_send(button);
            }));
            cx.spawn(async move |this, cx| {
                while let Ok(button) = rx.recv().await {
                    if this.update(cx, |this, cx| this.mouse_button_pressed(button, cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        if let Some(hook) = &self.mouse_hook {
            hook.set_buttons(self.config.mouse_buttons.iter().map(|b| b.button));
            hook.set_learning(self.mouse_learning);
        }
    }

    /// Atajos Ctrl+1…Ctrl+9.
    fn select_scene_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(id) = self.config.scenes.get(index).map(|s| s.id) {
            self.select_scene(id, cx);
        }
    }

    pub fn add_scene(&mut self, cx: &mut Context<Self>) {
        let scene = Scene::new(trf!("Escena {}", "Scene {}", self.config.scenes.len() + 1));
        self.config.active_scene = scene.id;
        self.config.scenes.push(scene);
        self.selected = None;
        self.scene_changed(cx);
    }

    fn duplicate_scene(&mut self, cx: &mut Context<Self>) {
        let mut copy = self.config.active_scene().clone();
        copy.id = crate::config::new_id();
        copy.name = trf!("{} (copia)", "{} (copy)", copy.name);
        for source in &mut copy.sources {
            source.id = crate::config::new_id();
        }
        self.config.active_scene = copy.id;
        self.config.scenes.push(copy);
        self.selected = None;
        self.scene_changed(cx);
    }

    fn delete_scene(&mut self, cx: &mut Context<Self>) {
        if self.config.scenes.len() <= 1 {
            return;
        }
        let id = self.config.active_scene;
        if let Some(ix) = self.config.scenes.iter().position(|s| s.id == id) {
            self.config.scenes.remove(ix);
        }
        if let Some(first) = self.config.scenes.first() {
            self.config.active_scene = first.id;
        }
        self.selected = None;
        self.scene_changed(cx);
    }

    #[cfg(test)]
    pub fn rename_scene(&mut self, name: String, cx: &mut Context<Self>) {
        self.rename_scene_by_id(self.config.active_scene, name, cx);
    }

    pub fn rename_scene_by_id(&mut self, scene_id: u64, name: String, cx: &mut Context<Self>) {
        let name = name.trim();
        if !name.is_empty()
            && let Some(scene) = self.config.scenes.iter_mut().find(|s| s.id == scene_id)
        {
            scene.name = name.to_string();
            self.scene_changed(cx);
        }
    }

    // ----- fuentes -----

    /// La fuente tal como está en el lienzo que se edita (posición, recorte y
    /// visibilidad de ese lienzo).
    pub fn source(&self, id: u64) -> Option<Source> {
        let canvas = self.editing_canvas();
        self.config.active_scene().sources.iter().find(|s| s.id == id).map(|s| s.view(canvas))
    }

    /// La fuente tal como está guardada (posición del lienzo principal).
    pub fn source_mut(&mut self, id: u64) -> Option<&mut Source> {
        self.config.active_scene_mut().sources.iter_mut().find(|s| s.id == id)
    }

    /// Edita la fuente tal como está en el lienzo que se edita: los cambios de
    /// posición, recorte y visibilidad van a ese lienzo; el resto, a la fuente.
    pub fn edit_source<R>(&mut self, id: u64, edit: impl FnOnce(&mut Source) -> R) -> Option<R> {
        let canvas = self.editing_canvas();
        let source = self.source_mut(id)?;
        if canvas == Canvas::Main {
            return Some(edit(source));
        }
        let mut view = source.view(canvas);
        let result = edit(&mut view);
        source.apply_view(canvas, view);
        Some(result)
    }

    /// Cambia la fuente guardada (`source_mut`). Sólo si `change` devuelve
    /// `true` cuenta como cambio de la escena (deshacer, motor, guardar).
    pub fn change_source(&mut self, id: u64, cx: &mut Context<Self>, change: impl FnOnce(&mut Source) -> bool) {
        if self.source_mut(id).is_some_and(change) {
            self.scene_changed(cx);
        }
    }

    /// Como `change_source`, pero en el lienzo que se edita (`edit_source`).
    pub fn change_source_view(&mut self, id: u64, cx: &mut Context<Self>, change: impl FnOnce(&mut Source) -> bool) {
        if self.edit_source(id, change) == Some(true) {
            self.scene_changed(cx);
        }
    }

    /// Vuelve a abrir la captura de una fuente (p. ej. recargar una página web).
    pub fn reload_source(&mut self, id: u64) {
        if let Some(source) = self.config.active_scene().sources.iter().find(|s| s.id == id) {
            self.engine.restart_capture(&source.kind);
        }
    }

    pub fn add_source(&mut self, name: String, kind: SourceKind, cx: &mut Context<Self>) -> u64 {
        let source = self.config.new_source(name, kind);
        let id = source.id;
        self.config.active_scene_mut().sources.push(source);
        self.selected = Some(id);
        self.scene_changed(cx);
        id
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected.take() {
            self.config.active_scene_mut().sources.retain(|s| s.id != id);
            self.scene_changed(cx);
        }
    }

    /// `delta` > 0 sube la fuente hacia el frente.
    /// Suelta la fuente arrastrada `id` en el sitio de `onto` en la lista.
    fn drop_source(&mut self, id: u64, onto: u64, cx: &mut Context<Self>) {
        self.focus_source(id, cx);
        if self.config.active_scene_mut().move_source(id, onto) {
            self.scene_changed(cx);
        }
    }

    fn reorder_selected(&mut self, delta: i32, cx: &mut Context<Self>) {
        let Some(id) = self.selected else { return };
        let sources = &mut self.config.active_scene_mut().sources;
        let Some(ix) = sources.iter().position(|s| s.id == id) else { return };
        let target = ix as i32 + delta;
        if target < 0 || target >= sources.len() as i32 {
            return;
        }
        sources.swap(ix, target as usize);
        self.scene_changed(cx);
    }

    fn nudge(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        let Some(id) = self.selected else { return };
        self.change_source_view(id, cx, |source| {
            if !source.locked {
                source.x += dx;
                source.y += dy;
            }
            !source.locked
        });
    }

    /// Ajusta la fuente al lienzo respetando su proporción nativa.
    pub fn fit_to_canvas(&mut self, id: u64, cx: &mut Context<Self>) {
        let (cw, ch) = (self.canvas().0 as f32, self.canvas().1 as f32);
        let native = self.engine.native_size(id);
        self.change_source_view(id, cx, |source| {
            // Con recorte se ajusta la parte visible, no la imagen completa.
            let (nw, nh) = native.map(|n| source.crop.visible(n)).unwrap_or((source.w.max(1.), source.h.max(1.)));
            let scale = (cw / nw).min(ch / nh);
            source.w = (nw * scale).round();
            source.h = (nh * scale).round();
            source.x = ((cw - source.w) / 2.).round();
            source.y = ((ch - source.h) / 2.).round();
            true
        });
    }

    pub fn center_source(&mut self, id: u64, cx: &mut Context<Self>) {
        let (cw, ch) = (self.canvas().0 as f32, self.canvas().1 as f32);
        self.change_source_view(id, cx, |source| {
            source.x = ((cw - source.w) / 2.).round();
            source.y = ((ch - source.h) / 2.).round();
            true
        });
    }

    // ----- cuenta atrás -----

    /// Modifica una cuenta atrás sin notificar todavía (`(cambió, redimensionó)`).
    pub(super) fn edit_countdown_silent(&mut self, id: u64, edit: impl FnOnce(&mut Countdown)) -> (bool, bool) {
        let editing_canvas = self.editing_canvas();
        let Some(source) = self.source_mut(id) else { return (false, false) };
        let SourceKind::Countdown(countdown) = &mut source.kind else { return (false, false) };
        let before = countdown.clone();
        edit(countdown);
        if *countdown == before {
            return (false, false);
        }
        let after = countdown.clone();
        // La caja se reajusta en cada lienzo que tenga su propia posición.
        let mut resized = relayout_countdown(source, &before, &after);
        if source.vertical.is_some() {
            let mut view = source.view(Canvas::Vertical);
            if relayout_countdown(&mut view, &before, &after) {
                source.apply_view(Canvas::Vertical, view);
                resized |= editing_canvas == Canvas::Vertical;
            }
        }
        (true, resized)
    }

    /// Modifica una cuenta atrás. Si cambia el tamaño de su texto, la caja se
    /// redimensiona alrededor de su centro conservando la escala que tuviera.
    /// Devuelve `true` si la caja ha cambiado.
    pub fn edit_countdown(&mut self, id: u64, edit: impl FnOnce(&mut Countdown), cx: &mut Context<Self>) -> bool {
        let (changed, resized) = self.edit_countdown_silent(id, edit);
        if changed {
            self.scene_changed(cx);
        }
        resized
    }

    /// Inicia, pausa o reanuda (y, si había terminado, vuelve a empezar).
    pub fn countdown_toggle(&mut self, id: u64, cx: &mut Context<Self>) {
        let now = now_ms();
        self.edit_countdown(id, |c| c.toggle(now), cx);
    }

    /// Para la cuenta atrás y la devuelve a la duración completa.
    pub fn countdown_reset(&mut self, id: u64, cx: &mut Context<Self>) {
        self.edit_countdown(id, Countdown::reset, cx);
    }

    /// Aplica «al mostrar» a las cuentas atrás que acaban de pasar a verse
    /// (mostrada con el ojo o al cambiar a su escena). Las recién creadas o
    /// pegadas no cuentan: antes no existían.
    fn countdowns_on_shown(&mut self) {
        let now = now_ms();
        for source in &mut self.config.active_scene_mut().sources {
            if let SourceKind::Countdown(c) = &mut source.kind
                && source.visible
                && self.countdowns_shown.get(&source.id) == Some(&false)
            {
                c.on_shown(now);
            }
        }
        self.countdowns_shown = countdowns_shown(&self.config);
    }

    /// Devuelve la caja de la cuenta atrás a su tamaño real (1:1), sin moverle el centro.
    pub fn countdown_actual_size(&mut self, id: u64, cx: &mut Context<Self>) {
        self.change_source_view(id, cx, |source| {
            let SourceKind::Countdown(countdown) = &source.kind else { return false };
            let Some((w, h)) = compositor::countdown_size(countdown) else { return false };
            let (cx_, cy_) = (source.x + source.w / 2., source.y + source.h / 2.);
            source.set_rect(((cx_ - w / 2.).round(), (cy_ - h / 2.).round(), w, h));
            true
        });
    }

    /// Recorta una fuente manteniendo en su sitio lo que ya se veía.
    pub fn set_crop(&mut self, id: u64, crop: Crop, cx: &mut Context<Self>) {
        let native = self.engine.native_size(id);
        self.change_source_view(id, cx, |source| {
            let changed = source.kind.supports_crop() && source.crop != crop;
            if changed {
                source.set_crop(crop, native);
            }
            changed
        });
    }

    // ----- interacción con el preview (coordenadas de lienzo) -----

    /// `crop_modifier` (Alt): las esquinas recortan en vez de escalar. Los
    /// tiradores laterales siempre recortan las fuentes que lo admiten.
    fn preview_mouse_down(&mut self, pos: (f32, f32), handle_radius: f32, crop_modifier: bool, cx: &mut Context<Self>) {
        self.target = EditTarget::Sources;
        // 1) Tiradores de la fuente seleccionada.
        if let Some(source) = self.selected.and_then(|id| self.source(id)).filter(|s| !s.locked && s.visible) {
            let hit = handles(source.rect()).into_iter().find(|((hx, hy), _)| {
                (pos.0 - hx).abs() <= handle_radius && (pos.1 - hy).abs() <= handle_radius
            });
            if let Some((_, edges)) = hit {
                let corner = edges.count_ones() == 2;
                // Sin un frame todavía no se conoce el tamaño original y no se puede recortar.
                let native = self.engine.native_size(source.id).filter(|_| source.kind.supports_crop());
                let kind = match native {
                    Some(native) if !corner || crop_modifier => DragKind::Crop(edges, native),
                    _ => DragKind::Resize(edges),
                };
                self.drag = Some(Drag {
                    id: source.id,
                    kind,
                    start_mouse: pos,
                    start_rect: source.rect(),
                    start_crop: source.crop,
                    covered_by: None,
                });
                return;
            }
        }
        // 2) Fuente bajo el cursor, de delante hacia atrás. Las bloqueadas (un
        // fondo, un overlay a pantalla completa) sólo cuentan si no hay otra.
        let canvas = self.editing_canvas();
        let under = |source: &&Source| {
            let l = source.layout(canvas);
            l.visible && pos.0 >= l.x && pos.0 <= l.x + l.w && pos.1 >= l.y && pos.1 <= l.y + l.h
        };
        let sources = &self.config.active_scene().sources;
        let top = sources.iter().rev().filter(under).find(|s| !s.locked).or_else(|| sources.iter().rev().find(under));
        // Dentro de la seleccionada se arrastra ésa, aunque otra la tape.
        let selected = sources.iter().find(|s| Some(s.id) == self.selected && !s.locked).filter(under);
        let hit = selected.or(top);
        self.drag = hit.filter(|s| !s.locked).map(|source| {
            let l = source.layout(canvas);
            Drag {
                id: source.id,
                kind: DragKind::Move,
                start_mouse: pos,
                start_rect: (l.x, l.y, l.w, l.h),
                start_crop: l.crop,
                covered_by: top.map(|s| s.id).filter(|id| *id != source.id),
            }
        });
        self.selected = hit.map(|s| s.id);
        cx.notify();
    }

    fn preview_mouse_move(&mut self, pos: (f32, f32), free: bool, snap: f32, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.drag else { return };
        let (dx, dy) = (pos.0 - drag.start_mouse.0, pos.1 - drag.start_mouse.1);
        if drag.covered_by.is_some() {
            // Aún puede ser un clic en la de encima: un temblor no cuenta como arrastre.
            if dx.hypot(dy) <= snap / 2. {
                return;
            }
            drag.covered_by = None;
        }
        let Some(drag) = &self.drag else { return };
        let (sx, sy, sw, sh) = drag.start_rect;
        let (cw, ch) = (self.canvas().0 as f32, self.canvas().1 as f32);
        let mut crop = drag.start_crop;
        let rect = match drag.kind {
            DragKind::Move => {
                let snap_axis = |value: f32, size: f32, canvas: f32| {
                    [0., canvas - size, (canvas - size) / 2.]
                        .into_iter()
                        .find(|target| (value - target).abs() <= snap)
                        .unwrap_or(value)
                };
                let (x, y) = (sx + dx, sy + dy);
                let (x, y) = if free { (x, y) } else { (snap_axis(x, sw, cw), snap_axis(y, sh, ch)) };
                (x.round(), y.round(), sw, sh)
            }
            DragKind::Resize(edges) if edges.count_ones() == 1 => {
                // Lateral: cambia un solo eje.
                let (mut x, mut y, mut w, mut h) = (sx, sy, sw, sh);
                match edges {
                    LEFT => (x, w) = (sx + dx.min(sw - 16.), (sw - dx).max(16.)),
                    RIGHT => w = (sw + dx).max(16.),
                    TOP => (y, h) = (sy + dy.min(sh - 16.), (sh - dy).max(16.)),
                    _ => h = (sh + dy).max(16.),
                }
                (x.round(), y.round(), w.round(), h.round())
            }
            DragKind::Resize(edges) => {
                let right = edges & RIGHT != 0;
                let bottom = edges & BOTTOM != 0;
                let w = (sw + if right { dx } else { -dx }).max(16.);
                let h = if free { (sh + if bottom { dy } else { -dy }).max(16.) } else { w * sh / sw.max(1.) };
                let x = if right { sx } else { sx + sw - w };
                let y = if bottom { sy } else { sy + sh - h };
                (x.round(), y.round(), w.round(), h.round())
            }
            DragKind::Crop(edges, native) => {
                let (rect, new_crop) = drag_crop(edges, (dx, dy), native, drag.start_rect, drag.start_crop);
                crop = new_crop;
                rect
            }
        };
        let id = drag.id;
        let canvas = self.editing_canvas();
        if self.source_mut(id).is_some_and(|source| source.set_geometry(canvas, rect, crop)) {
            self.engine.set_source_geometry(id, canvas, rect, crop);
            // Al soltar (`preview_mouse_up`) se notifica a toda la ventana.
            self.preview_signal.update(cx, |_, cx| cx.notify());
        }
    }

    fn preview_mouse_up(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.drag.take() {
            if let Some(id) = drag.covered_by {
                self.selected = Some(id);
                cx.notify();
                return;
            }
            // Cada arrastre es un paso propio de deshacer.
            self.history.record(&self.config.scenes, self.config.active_scene, false);
            self.dirty = true;
            cx.notify();
        }
    }

    pub fn open_chat_window(&self, cx: &mut Context<Self>) {
        let main = cx.entity();
        cx.defer(move |cx| super::chat_window::open(&main, cx));
    }

    /// Se llama con cada paso al mover la ventana: se guarda luego, con lo demás.
    pub fn remember_chat_window(&mut self, bounds: [f32; 4]) {
        if self.config.ui.chat_window.bounds != Some(bounds) {
            self.config.ui.chat_window.bounds = Some(bounds);
            self.dirty = true;
        }
    }

    /// Letra de la ventana del chat; sin `steps`, la normal.
    pub fn zoom_chat_window(&mut self, steps: Option<i32>, cx: &mut Context<Self>) {
        let zoom = &mut self.config.ui.chat_window.zoom;
        *zoom = steps.map_or(0, |steps| (*zoom + steps).clamp(CHAT_ZOOM.0, CHAT_ZOOM.1));
        self.settings_changed(cx);
    }

    // ----- emisión y grabación -----

    /// Botón y atajo de emisión: al iniciar, antes revisa que todo esté en
    /// orden y, si algo no lo está, pregunta si emitir igualmente.
    pub fn toggle_stream(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.engine.is_streaming() {
            self.engine.stop_stream();
            self.stats = self.engine.stats();
            self.viewers = Viewers::default();
            cx.notify();
            return;
        }
        let problems = self.preflight();
        if problems.is_empty() {
            self.start_stream(window, cx);
            return;
        }
        let detail = problems.iter().map(|p| format!("• {p}")).collect::<Vec<_>>().join("\n");
        let answer = window.prompt(
            PromptLevel::Warning,
            tr("Revisa esto antes de emitir", "Check this before streaming"),
            Some(&detail),
            &[tr("Emitir igualmente", "Stream anyway"), tr("Cancelar", "Cancel")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                this.update_in(cx, |m, window, cx| m.start_stream(window, cx)).ok();
            }
        })
        .detach();
    }

    /// Inicia la emisión sin más comprobaciones.
    pub fn start_stream(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_chat_sample(cx);
        if let Err(error) = self.engine.start_stream(&self.config) {
            window.push_notification(
                Notification::error(format!("{error:#}"))
                    .title(tr("No se pudo iniciar la transmisión", "Couldn't start streaming")),
                cx,
            );
        } else {
            self.youtube.read(cx).stream_started();
        }
        self.stats = self.engine.stats();
        cx.notify();
    }

    /// Páginas donde se prepara el directo de los destinos activos, sin repetir
    /// (YouTube puede tener dos señales).
    fn live_pages(&self, cx: &App) -> Vec<String> {
        let mut pages = Vec::new();
        for dest in self.config.destinations.iter().filter(|d| d.enabled) {
            let page = match (dest.platform, &self.twitch.read(cx).user, &self.config.youtube) {
                (Platform::Twitch, Some(user), _) => Some(user.edit_stream_info_url()),
                (Platform::YouTube, _, Some(account)) => {
                    account.live_page().or_else(|| Platform::YouTube.live_page().map(String::from))
                }
                (platform, _, _) => platform.live_page().map(String::from),
            };
            pages.extend(page.filter(|p| !pages.contains(p)));
        }
        pages
    }

    /// Abre `live_pages` en una ventana nueva de Helium.
    fn open_live_pages(&self, window: &mut Window, cx: &mut Context<Self>) {
        let pages = self.live_pages(cx);
        if pages.is_empty() {
            return;
        }
        // Helium instalado por usuario o para todos; si no está, cada página en el
        // navegador predeterminado.
        let helium = ::platform::shell::find_app(&[r"imput\Helium\Application\chrome.exe", r"Helium\Application\chrome.exe"]);
        let opened = cx.background_spawn(async move {
            match helium {
                Some(exe) => {
                    let mut args = vec!["--new-window"];
                    args.extend(pages.iter().map(String::as_str));
                    ::platform::shell::launch(&exe, &args).map_err(|e| e.to_string())
                }
                None if pages.iter().all(|p| ::platform::shell::open_url(p)) => Ok(()),
                None => Err(tr("No se encontró Helium ni un navegador predeterminado", "Helium or a default browser was not found").into()),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let error = match opened.await {
                Ok(()) => return,
                Err(e) => e,
            };
            this.update_in(cx, |_, window, cx| {
                window.push_notification(
                    Notification::error(error).title(tr("No se pudo abrir Helium", "Couldn't open Helium")),
                    cx,
                );
            })
            .ok();
        })
        .detach();
    }

    /// Lo que conviene revisar antes de emitir: micrófono silenciado o sin
    /// señal, fuentes en negro o sin imagen y destinos activos sin clave.
    pub fn preflight(&self) -> Vec<String> {
        let mic_live = self.engine.mixer().mic.is_live();
        let health = self.engine.frame_health(self.config.active_scene());
        preflight_problems(&self.config, mic_live, &health)
    }

    pub fn toggle_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_chat_sample(cx);
        if self.engine.is_recording() {
            if let Some(path) = self.engine.stop_record() {
                let reveal = path.clone();
                window.push_notification(
                    Notification::success(path.file_name().unwrap_or_default().to_string_lossy().to_string())
                        .title(tr("Grabación guardada", "Recording saved"))
                        .on_click(move |_, _, cx| cx.reveal_path(&reveal)),
                    cx,
                );
            }
        } else if let Err(error) = self.engine.start_record(&self.config) {
            window.push_notification(
                Notification::error(format!("{error:#}"))
                    .title(tr("No se pudo iniciar la grabación", "Couldn't start recording")),
                cx,
            );
        }
        self.stats = self.engine.stats();
        cx.notify();
    }

    /// Pausa la grabación o la reanuda, en el mismo archivo.
    pub fn toggle_record_pause(&mut self, cx: &mut Context<Self>) {
        if self.engine.set_record_paused(!self.engine.stats().record_paused) {
            self.stats = self.engine.stats();
            cx.notify();
        }
    }

    /// Simula un arrastre completo en el preview (coordenadas de lienzo).
    #[cfg(test)]
    pub fn test_drag(&mut self, from: (f32, f32), to: (f32, f32), free: bool, cx: &mut Context<Self>) {
        self.preview_mouse_down(from, 12., false, cx);
        self.preview_mouse_move(to, free, 10., cx);
        self.preview_mouse_up(cx);
    }

    /// Cada paso de un arrastre en el preview por separado: pulsar, mover (`Some`) o soltar (`None`).
    #[cfg(test)]
    pub fn test_drag_step(&mut self, step: Option<(f32, f32)>, pressed: bool, cx: &mut Context<Self>) {
        match (step, pressed) {
            (Some(pos), true) => self.preview_mouse_down(pos, 12., false, cx),
            (Some(pos), false) => self.preview_mouse_move(pos, true, 0., cx),
            (None, _) => self.preview_mouse_up(cx),
        }
    }

    fn dest_stats(&self, id: u64) -> Option<&DestStats> {
        self.stats.dests.iter().find(|d| d.id == id)
    }
}

/// Crea un manejador de eventos que actúa sobre `MainView`.
pub fn on<E: 'static>(
    main: &Entity<MainView>,
    f: impl Fn(&mut MainView, &E, &mut Window, &mut Context<MainView>) + 'static,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let main = main.clone();
    move |event, window, cx| main.update(cx, |m, cx| f(m, event, window, cx))
}

// =====================================================================
// Shell: raíz de la ventana
// =====================================================================

#[derive(PartialEq, Eq)]
enum CloseState {
    Open,
    Confirming,
    Stopping,
}

pub struct Shell {
    close_state: CloseState,
    main: Entity<MainView>,
    top: Entity<TopBar>,
    preview: Entity<PreviewView>,
    dock: Entity<Dock>,
    status: Entity<StatusBar>,
    /// Vúmetros (~60 Hz): su nivel lo pinta `Shell` encima del panel inferior.
    meters: Entity<Meters>,
    meter_slots: MeterSlots,
    chat_panel: Entity<LivePanel>,
    /// Panel de chat a la derecha del preview (alguna cuenta conectada y panel no oculto).
    show_chat: bool,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

fn chat_panel_visible(main: &Entity<MainView>, cx: &App) -> bool {
    let m = main.read(cx);
    m.config.ui.twitch_panel && m.has_chat_accounts() && m.chat_window.is_none()
}

impl Shell {
    pub fn new(config: Config, window: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::twitch::set_client_id(&config.twitch_client_id);
        let (engine, preview_rx) = Engine::new(&config);
        let main = cx.new(|cx| MainView::new(config, engine.clone(), cx));
        let top = cx.new(|cx| TopBar::new(main.clone(), cx));
        let meters = cx.new(|cx| Meters::new(engine.clone(), cx));
        main.update(cx, |m, _| m.meters = Some(meters.clone()));
        let meter_slots = MeterSlots::default();
        let dock = cx.new(|cx| Dock::new(main.clone(), meters.clone(), meter_slots.clone(), cx));
        let status = cx.new(|cx| StatusBar::new(main.clone(), cx));
        let preview = cx.new(|cx| PreviewView::new(main.clone(), engine, preview_rx, meters.clone(), cx));
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        // Twitch y YouTube: retoman las sesiones guardadas y se prepara el panel de chat.
        let (twitch, youtube) = {
            let m = main.read(cx);
            (m.twitch.clone(), m.youtube.clone())
        };
        let (twitch_account, youtube_account) = {
            let config = &main.read(cx).config;
            (config.twitch.clone(), config.youtube.clone())
        };
        let handle = window.window_handle();
        main.update(cx, |m, _| m.tools.window = Some(handle));
        twitch.update(cx, |t, cx| t.start(twitch_account, handle, cx));
        youtube.update(cx, |y, cx| y.start(youtube_account, handle, cx));
        let (kick, kick_channel) = main.read_with(cx, |m, _| (m.kick.clone(), m.config.kick_chat_channel.clone()));
        kick.update(cx, |k, cx| k.read_channel(&kick_channel, cx));
        let updater = main.read(cx).updater.clone();
        updater.update(cx, |u, cx| u.start(handle, cx));
        // Desde el menú, también con el foco en un diálogo.
        App::on_action(cx, move |_: &super::CheckForUpdates, cx| updater.update(cx, |u, cx| u.check(true, cx)));
        let chat_panel = cx.new(|cx| LivePanel::new(main.clone(), window, cx));
        let show_chat = chat_panel_visible(&main, cx);
        let _subs = vec![
            cx.observe(&main, |this: &mut Self, main, cx| {
                let show = chat_panel_visible(&main, cx);
                if show != this.show_chat {
                    this.show_chat = show;
                    cx.notify();
                }
            }),
            cx.observe(&meters, |_, _, cx| cx.notify()),
        ];
        // Al cambiar de app con Ctrl pulsado no llega la suelta de la tecla.
        cx.observe_window_activation(window, |this: &mut Self, window, cx| {
            let active = window.is_window_active();
            this.main.read(cx).engine.set_preview_background(!active);
            if !active {
                this.dock.update(cx, |dock, cx| dock.set_scene_hints(false, cx));
            }
        })
        .detach();

        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            shell.update(cx, |s, cx| s.request_close(window, cx)).ok();
            false
        });
        // El menú y Ctrl+Q también funcionan con el foco en un diálogo de ajustes.
        let shell = cx.weak_entity();
        App::on_action(cx, move |_: &super::Quit, cx| {
            let shell = shell.clone();
            cx.defer(move |cx| {
                handle
                    .update(cx, |_, window, cx| {
                        shell.update(cx, |s, cx| s.request_close(window, cx)).ok();
                    })
                    .ok();
            });
        });
        cx.on_app_quit(|shell, cx| {
            let engine = shell.shutdown(cx);
            cx.background_spawn(async move { engine.wait_for_outputs() })
        })
        .detach();

        // El chat estaba en su ventana al salir.
        main.update(cx, |m, cx| {
            if m.config.ui.chat_window.open && m.has_chat_accounts() {
                m.open_chat_window(cx);
            }
        });

        // Flags de depuración: --settings[=N], --stream, --record (se ejecutan tras abrir la ventana).
        let args: Vec<String> = std::env::args().collect();
        if args.iter().any(|a| a.starts_with("--settings") || a == "--stream" || a == "--record") {
            let main = main.clone();
            cx.spawn_in(window, async move |_, cx| {
                cx.background_executor().timer(Duration::from_millis(1200)).await;
                main.update_in(cx, |m, window, cx| {
                    if crate::flag(&args, "--stream") {
                        m.toggle_stream(window, cx);
                    }
                    if crate::flag(&args, "--record") {
                        m.toggle_record(window, cx);
                    }
                    if let Some(arg) = args.iter().find(|a| a.starts_with("--settings")) {
                        let tab = arg.split('=').nth(1).and_then(|t| t.parse().ok()).unwrap_or(0);
                        settings::open_tab(m, tab, window, cx);
                    }
                })
                .ok();
            })
            .detach();
        }

        Self {
            close_state: CloseState::Open, main, top, preview, dock, status, meters, meter_slots,
            chat_panel, show_chat, focus, _subs,
        }
    }
}

impl Shell {
    fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_state != CloseState::Open {
            return;
        }
        let engine = &self.main.read(cx).engine;
        let detail = match (engine.is_streaming(), engine.is_recording()) {
            (true, true) => tr(
                "Se detendrá la retransmisión y se guardará la grabación antes de salir.",
                "The stream will stop and the recording will be saved before quitting.",
            ),
            (true, false) => tr(
                "Se detendrá la retransmisión antes de salir.",
                "The stream will stop before quitting.",
            ),
            (false, true) => tr(
                "Se guardará la grabación antes de salir.",
                "The recording will be saved before quitting.",
            ),
            (false, false) => return self.finish_close(window, cx),
        };
        self.close_state = CloseState::Confirming;
        let answer = window.prompt(
            PromptLevel::Warning,
            tr("¿Quieres salir de SignalFrame?", "Quit SignalFrame?"),
            Some(detail),
            &[
                PromptButton::cancel(tr("Cancelar", "Cancel")),
                PromptButton::new(tr("Detener y salir", "Stop and quit")),
            ],
            cx,
        );
        cx.spawn_in(window, async move |shell, cx| {
            let confirmed = answer.await == Ok(1);
            shell
                .update_in(cx, |shell, window, cx| {
                    if confirmed {
                        shell.finish_close(window, cx);
                    } else {
                        shell.close_state = CloseState::Open;
                    }
                })
                .ok();
        })
        .detach();
    }

    fn shutdown(&mut self, cx: &mut Context<Self>) -> Engine {
        if self.close_state != CloseState::Stopping {
            self.close_state = CloseState::Stopping;
            // Los tokens renovados en segundo plano, antes del último guardado.
            let (twitch, youtube) = self.main.read_with(cx, |m, _| (m.twitch.clone(), m.youtube.clone()));
            twitch.update(cx, |t, cx| t.sync_tokens(cx));
            youtube.update(cx, |y, cx| y.sync_tokens(cx));
            self.main.update(cx, |m, _| {
                m.save_now();
                m.engine.shutdown();
            });
        }
        self.main.read(cx).engine.clone()
    }

    fn finish_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let engine = self.shutdown(cx);
        window.close_all_dialogs(cx);
        // La app termina al cerrarse la última ventana.
        if let Some(chat) = self.main.read(cx).chat_window {
            cx.defer(move |cx| _ = chat.update(cx, |_, window, _| window.remove_window()));
        }
        cx.notify();
        let stopped = cx.background_spawn(async move { engine.wait_for_outputs() });
        window
            .spawn(cx, async move |cx| {
                stopped.await;
                cx.update(|window, _| window.remove_window()).ok();
            })
            .detach();
    }

    #[cfg(test)]
    pub fn main(&self) -> &Entity<MainView> {
        &self.main
    }

    /// Rectángulo del vídeo en pantalla tal como lo registró el último frame pintado.
    #[cfg(test)]
    pub fn preview_video_rect(&self, cx: &App) -> Option<Bounds<Pixels>> {
        self.preview_canvas_rect(self.main.read(cx).editing_canvas(), cx)
    }

    /// Rectángulo en pantalla de un lienzo visible en el preview.
    #[cfg(test)]
    pub fn preview_canvas_rect(&self, canvas: Canvas, cx: &App) -> Option<Bounds<Pixels>> {
        self.preview.read(cx).rects(cx).into_iter().find(|(c, _)| *c == canvas).map(|(_, r)| r)
    }

    #[cfg(test)]
    pub fn chat_panel(&self) -> Option<&Entity<LivePanel>> {
        self.show_chat.then_some(&self.chat_panel)
    }

    /// Estado de las columnas redimensionables del panel inferior.
    #[cfg(test)]
    pub fn dock_columns(&self, cx: &App) -> Entity<ResizableState> {
        self.dock.read(cx).columns.clone()
    }

    /// Veces que se han construido el panel inferior y la barra de estado.
    #[cfg(test)]
    pub fn dock_renders(&self, cx: &App) -> (usize, usize) {
        (self.dock.read(cx).renders, self.status.read(cx).renders)
    }

    #[cfg(test)]
    pub fn notify_dock(&self, cx: &mut App) {
        self.dock.update(cx, |_, cx| cx.notify());
    }

    /// Veces que se ha construido cada columna del panel inferior (escenas,
    /// fuentes, mezclador, destinos y controles).
    #[cfg(test)]
    pub fn dock_panel_renders(&self, cx: &App) -> [usize; 5] {
        self.dock.read(cx).panels.each_ref().map(|panel| panel.read(cx).renders)
    }

    /// Veces que se ha construido el preview.
    #[cfg(test)]
    pub fn preview_renders(&self, cx: &App) -> usize {
        self.preview.read(cx).renders
    }

    /// Dónde se pintan las barras de los vúmetros.
    #[cfg(test)]
    pub fn meter_slots(&self) -> [Option<(Bounds<Pixels>, Bounds<Pixels>)>; 6] {
        *self.meter_slots.borrow()
    }

    /// Simula un frame nuevo del preview (lo que hace el motor 30-60 veces por segundo).
    #[cfg(test)]
    pub fn notify_preview(&self, cx: &mut App) {
        self.preview.update(cx, |_, cx| cx.notify());
    }

    /// Vúmetros del mezclador.
    #[cfg(test)]
    pub fn dock_meters(&self) -> Entity<Meters> {
        self.meters.clone()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.close_state == CloseState::Stopping {
            return v_flex().size_full().bg(cx.theme().background).items_center().justify_center()
                .child(tr("Cerrando SignalFrame…", "Closing SignalFrame…")).into_any_element();
        }
        let main = &self.main;
        let top_style = StyleRefinement::default().w_full().h(px(TOP_HEIGHT)).flex_none();
        let dock_height = clamp_dock_height(main.read(cx).config.ui.dock_height, window.viewport_size().height.into());
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .key_context("SignalFrame")
            .track_focus(&self.focus)
            // Arrastre del borde superior del panel inferior: cambia su altura.
            .on_drag_move(cx.listener(|this, ev: &DragMoveEvent<DockResize>, _, cx| {
                let bottom: f32 = ev.bounds.bottom().into();
                let wanted = bottom - f32::from(ev.event.position.y) - STATUS_HEIGHT;
                let height = clamp_dock_height(wanted.max(DOCK_MIN_HEIGHT), ev.bounds.size.height.into()).round();
                this.main.update(cx, |m, _| {
                    if m.config.ui.dock_height != height {
                        m.config.ui.dock_height = height;
                        m.dirty = true;
                    }
                });
                cx.notify();
            }))
            .on_modifiers_changed(cx.listener(|this, ev: &ModifiersChangedEvent, _, cx| {
                let m = ev.modifiers;
                let only_cmd = m.control && !(m.shift || m.alt || m.platform);
                this.dock.update(cx, |dock, cx| dock.set_scene_hints(only_cmd, cx));
            }))
            .on_action(on(main, |m, _: &OpenSettings, window, cx| settings::open(m, window, cx)))
            .on_action(on(main, |_, _: &ShowAbout, window, cx| super::about::open(window, cx)))
            .on_action(on(main, |m, _: &ToggleStream, window, cx| m.toggle_stream(window, cx)))
            .on_action(on(main, |m, _: &ToggleRecord, window, cx| m.toggle_record(window, cx)))
            .on_action(on(main, |m, _: &DeleteSelected, _, cx| m.delete_selected(cx)))
            .on_action(on(main, |m, _: &Undo, _, cx| m.undo(cx)))
            .on_action(on(main, |m, _: &Redo, _, cx| m.redo(cx)))
            .on_action(on(main, |m, _: &CopyItem, window, cx| m.copy_selection(window, cx)))
            .on_action(on(main, |m, _: &PasteItem, _, cx| m.paste(cx)))
            .on_action(on(main, |m, _: &ToggleChatPanel, _, cx| m.toggle_chat_panel(cx)))
            .on_action(on(main, |m, _: &ChatZoomIn, _, cx| m.zoom_chat(1, cx)))
            .on_action(on(main, |m, _: &ChatZoomOut, _, cx| m.zoom_chat(-1, cx)))
            .on_action(on(main, |m, _: &ChatZoomReset, _, cx| {
                let zoom = m.config.ui.chat_zoom;
                m.zoom_chat(-zoom, cx);
            }))
            .on_action(on(main, |m, _: &NudgeLeft, _, cx| m.nudge(-1., 0., cx)))
            .on_action(on(main, |m, _: &NudgeRight, _, cx| m.nudge(1., 0., cx)))
            .on_action(on(main, |m, _: &NudgeUp, _, cx| m.nudge(0., -1., cx)))
            .on_action(on(main, |m, _: &NudgeDown, _, cx| m.nudge(0., 1., cx)))
            .on_action(on(main, |m, _: &Scene1, _, cx| m.select_scene_index(0, cx)))
            .on_action(on(main, |m, _: &Scene2, _, cx| m.select_scene_index(1, cx)))
            .on_action(on(main, |m, _: &Scene3, _, cx| m.select_scene_index(2, cx)))
            .on_action(on(main, |m, _: &Scene4, _, cx| m.select_scene_index(3, cx)))
            .on_action(on(main, |m, _: &Scene5, _, cx| m.select_scene_index(4, cx)))
            .on_action(on(main, |m, _: &Scene6, _, cx| m.select_scene_index(5, cx)))
            .on_action(on(main, |m, _: &Scene7, _, cx| m.select_scene_index(6, cx)))
            .on_action(on(main, |m, _: &Scene8, _, cx| m.select_scene_index(7, cx)))
            .on_action(on(main, |m, _: &Scene9, _, cx| m.select_scene_index(8, cx)))
            .child(AnyView::from(self.top.clone()).cached(top_style))
            .child(
                div()
                    .flex()
                    .map(|el| if main.read(cx).config.ui.chat_left { el.flex_row_reverse() } else { el.flex_row() })
                    .flex_1()
                    .min_h(px(PREVIEW_MIN_HEIGHT))
                    .w_full()
                    .child(self.preview.clone())
                    // Cacheado: si no, se volvería a construir con cada frame del preview.
                    .when(self.show_chat, |el| {
                        let style = StyleRefinement::default()
                            .w(px(super::live_panel::PANEL_WIDTH))
                            .flex_none()
                            .h_full()
                            .min_h_0();
                        el.child(AnyView::from(self.chat_panel.clone()).cached(style))
                    }),
            )
            .child(
                v_flex()
                    .relative()
                    .flex_none()
                    .w_full()
                    .h(px(dock_height + STATUS_HEIGHT))
                    .child(AnyView::from(self.dock.clone()).cached(StyleRefinement::default().w_full().h(px(dock_height))))
                    .child(
                        AnyView::from(self.status.clone())
                            .cached(StyleRefinement::default().w_full().flex_none().h(px(STATUS_HEIGHT))),
                    )
                    // El nivel de los vúmetros, encima de sus pistas (ver `MeterSlots`).
                    .child({
                        let slots = self.meter_slots.clone();
                        let db = self.meters.read(cx).db;
                        let audio = &main.read(cx).config.audio;
                        let active = [
                            audio.mic_enabled && !audio.mic_muted,
                            audio.system_enabled && !audio.system_muted,
                            true,
                        ];
                        let gray = cx.theme().border;
                        canvas(
                            |_, _, _| {},
                            move |_, _, window, _| paint_meter_levels(window, &slots.borrow(), db, active, gray),
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                    })
                    .child(
                        resize_handle::<DockResize, DockResize>("dock-height", Axis::Vertical)
                            .with_appearance(divider_handle())
                            .on_drag(DockResize, |drag, _, _, cx| {
                                cx.stop_propagation();
                                cx.new(|_| drag.clone())
                            })
                            // Doble clic: vuelve a la altura por defecto.
                            .on_double_click(on(main, |m, _: &ClickEvent, _, cx| {
                                m.config.ui.dock_height = 0.;
                                m.settings_changed(cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}

/// Fuente que se arrastra en la lista para cambiar su orden.
#[derive(Clone)]
struct DraggedSource {
    id: u64,
    /// Su fila en la lista al empezar (0 = la de delante).
    row: usize,
    name: SharedString,
    icon: Icon,
}

impl Render for DraggedSource {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .h(px(30.))
            .max_w(px(260.))
            .pl_2()
            .pr_3()
            .gap_2()
            .rounded(theme.radius)
            .bg(palette::row_selected())
            .border_1()
            .border_color(palette::brand())
            .shadow_md()
            .opacity(0.92)
            .child(self.icon.clone().small().text_color(palette::on_selected_muted()))
            .child(div().min_w_0().truncate().text_sm().text_color(palette::on_selected()).child(self.name.clone()))
    }
}

/// Carga del arrastre que cambia la altura del panel inferior.
#[derive(Clone)]
struct DockResize;

impl Render for DockResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Altura del panel inferior (sin la barra de estado): la guardada o la de por
/// defecto, sin bajar del mínimo ni dejar el preview sin sitio.
fn clamp_dock_height(saved: f32, window_height: f32) -> f32 {
    let wanted = if saved.is_finite() && saved > 0. { saved } else { DOCK_HEIGHT };
    let max = (window_height - TOP_HEIGHT - STATUS_HEIGHT - PREVIEW_MIN_HEIGHT).max(DOCK_MIN_HEIGHT);
    wanted.clamp(DOCK_MIN_HEIGHT, max)
}

// =====================================================================
// Barra superior
// =====================================================================

/// Datos de dispositivos para los diálogos de «Añadir fuente».
pub struct Devices {
    pub shareable: ShareableContent,
    pub cameras: Vec<DeviceInfo>,
}

impl Devices {
    /// Bloqueante (hasta ~3 s): llamar en segundo plano.
    pub fn load(kind: dialogs::NewSource) -> Self {
        if kind == dialogs::NewSource::Camera {
            Self { shareable: ShareableContent::default(), cameras: devices::list_cameras() }
        } else {
            Self { shareable: devices::list_shareable(), cameras: Vec::new() }
        }
    }
}
