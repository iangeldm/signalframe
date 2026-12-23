//! Herramientas del directo: atajos globales, repetición instantánea, modo
//! pausa, plantillas de escena, cambio automático de escena y modo juego.

use super::*;
use crate::config::{
    AutoSceneRule, ExtraAudio, ExtraAudioKind, Hotkey, KeyCombo, Layout,
};
use ::platform::hotkeys::{HotkeyEvent, Hotkeys, Keys, Watch};

/// Pico del micro silenciado (≈ −26 dB) a partir del cual cuenta como hablar.
const TALKING_PEAK: f32 = 0.05;
/// Segundos seguidos hablando en silencio antes de avisar.
const TALKING_SECS: u32 = 3;

/// Cómo estaba todo al entrar en pausa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Break {
    scene: u64,
    mic_muted: bool,
}

/// Estado de las herramientas del directo. No se guarda.
#[derive(Default)]
pub struct LiveTools {
    /// Ventana de la app: para avisos y diálogos que piden los atajos.
    pub window: Option<AnyWindowHandle>,
    hotkeys: Option<Hotkeys>,
    /// Ajustes espera la combinación que se va a asignar.
    pub learning: bool,
    pub on_break: Option<Break>,
    /// Hay un juego a pantalla completa y el modo juego está activado.
    pub gaming: bool,
    /// Última aplicación en primer plano vista por el cambio automático.
    front_app: String,
    pub replaying: bool,
    /// La puso en marcha el propio directo: se para con él.
    replay_auto: bool,
    saving_replay: bool,
    was_on_air: bool,
    talking_secs: u32,
    /// Se está hablando con el micro silenciado.
    pub talking_muted: bool,
    /// Entradas de audio adicionales que reciben señal.
    pub extras_live: Vec<u64>,
    /// Acción para la siguiente combinación que se pulse (`None`: la elige
    /// después en Ajustes).
    pub learning_for: Option<MouseAction>,
    /// La última combinación ya tenía otra acción.
    pub learn_taken: bool,
    /// Sonidos del soundboard en marcha, y la tarea que los vigila mientras.
    pub sounds_playing: Vec<u64>,
    pub(in crate::ui) sounds_poll: Option<Task<()>>,
    /// Volumen de cada entrada adicional.
    pub(super) extra_sliders: HashMap<u64, (Entity<SliderState>, Subscription)>,
}

/// Escenas listas para usar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneTemplate {
    Starting,
    Break,
    Ending,
}

impl SceneTemplate {
    pub const ALL: [SceneTemplate; 3] = [Self::Starting, Self::Break, Self::Ending];

    pub fn label(self) -> &'static str {
        match self {
            Self::Starting => tr("Empezamos pronto", "Starting soon"),
            Self::Break => tr("Ahora vuelvo", "Be right back"),
            Self::Ending => tr("Gracias por venir", "Thanks for watching"),
        }
    }

    /// Fondo, título y, salvo en la despedida, una cuenta atrás que arranca sola.
    pub(super) fn build(self, config: &Config) -> Scene {
        let mut scene = Scene::new(self.label());
        let mut add = |name: &str, kind: SourceKind, (x, y, w, h): Rect| {
            let place = |(cw, ch): (u32, u32)| {
                let (cw, ch) = (cw as f32, ch as f32);
                ((cw * x).round(), (ch * y).round(), (cw * w).round(), (ch * h).round())
            };
            let mut source = config.new_source(name, kind);
            (source.x, source.y, source.w, source.h) = place(config.canvas_size(Canvas::Main));
            if let Some(vertical) = &mut source.vertical {
                let (x, y, w, h) = place(config.canvas_size(Canvas::Vertical));
                *vertical = Layout { x, y, w, h, ..*vertical };
            }
            scene.sources.push(source);
        };
        add(tr("Fondo", "Background"), SourceKind::Color { rgb: 0x0C0C0C }, (0., 0., 1., 1.));
        let title = SourceKind::Text { text: self.label().into(), size: 120., rgb: 0xFFFFFF };
        add(tr("Título", "Title"), title, (0.1, 0.32, 0.8, 0.16));
        if self != Self::Ending {
            add(tr("Cuenta atrás", "Countdown"), SourceKind::Countdown(Countdown::default()), (0.3, 0.52, 0.4, 0.16));
        }
        scene
    }
}

pub(super) fn to_keys(k: KeyCombo) -> Keys {
    Keys { vk: k.vk, ctrl: k.ctrl, alt: k.alt, shift: k.shift, win: k.win }
}

/// «Ctrl + Mayús + F9».
pub fn combo_name(k: KeyCombo) -> String {
    let mods = [(k.ctrl, "Ctrl"), (k.alt, "Alt"), (k.shift, tr("Mayús", "Shift")), (k.win, "Win")];
    let mut parts: Vec<String> = mods.iter().filter(|(on, _)| *on).map(|(_, name)| name.to_string()).collect();
    parts.push(::platform::hotkeys::key_name(k.vk));
    parts.join(" + ")
}

impl MainView {
    /// Ejecuta `f` con la ventana, cuando acabe lo que esté en curso.
    pub(super) fn in_window(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(window) = self.tools.window else { return };
        let weak = cx.weak_entity();
        cx.defer(move |cx| {
            window.update(cx, |_, window, cx| weak.update(cx, |m, cx| f(m, window, cx)).ok()).ok();
        });
    }

    pub(in crate::ui) fn toast(&self, notification: Notification, cx: &mut Context<Self>) {
        self.in_window(cx, |_, window, cx| window.push_notification(notification, cx));
    }

    // ----- atajos globales -----

    /// El hilo que escucha el teclado sólo existe si hay algún atajo.
    pub(in crate::ui) fn apply_hotkeys(&mut self, cx: &mut Context<Self>) {
        let wanted = self.tools.learning || !self.config.hotkeys.is_empty();
        // En los tests no se toca el teclado del sistema.
        if self.tools.hotkeys.is_none() && wanted && !cfg!(test) {
            let (tx, rx) = async_channel::unbounded::<HotkeyEvent>();
            self.tools.hotkeys = Some(Hotkeys::start(move |event| {
                let _ = tx.try_send(event);
            }));
            cx.spawn(async move |this, cx| {
                while let Ok(event) = rx.recv().await {
                    if this.update(cx, |this, cx| this.on_hotkey(event, cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
        }
        if let Some(hotkeys) = &self.tools.hotkeys {
            let watch = |h: &Hotkey| Watch { keys: to_keys(h.keys), loose: h.action == MouseAction::PushToTalk };
            hotkeys.set_watched(self.config.hotkeys.iter().map(watch).collect());
            hotkeys.set_learning(self.tools.learning);
        }
    }

    pub fn on_hotkey(&mut self, event: HotkeyEvent, cx: &mut Context<Self>) {
        match event {
            HotkeyEvent::Learned(k) => {
                self.tools.learning = false;
                let keys = KeyCombo { vk: k.vk, ctrl: k.ctrl, alt: k.alt, shift: k.shift, win: k.win };
                let target = self.tools.learning_for.take();
                self.tools.learn_taken = target.is_some_and(|t| self.config.hotkeys.iter().any(|h| h.keys == keys && h.action != t));
                if !self.config.hotkeys.iter().any(|h| h.keys == keys) {
                    if let Some(target) = target {
                        // Una tecla por acción: la nueva sustituye a la anterior.
                        self.config.hotkeys.retain(|h| h.action != target);
                    }
                    self.config.hotkeys.push(Hotkey { keys, action: target.unwrap_or(MouseAction::ToggleMic) });
                }
                self.apply_hotkeys(cx);
                self.settings_changed(cx);
            }
            HotkeyEvent::Pressed(ix) => match self.config.hotkeys.get(ix).map(|h| h.action) {
                Some(MouseAction::PushToTalk) => self.engine.set_talking(true),
                Some(action) => self.run_mouse_action(action, cx),
                None => {}
            },
            HotkeyEvent::Released(ix) => {
                if self.config.hotkeys.get(ix).is_some_and(|h| h.action == MouseAction::PushToTalk) {
                    self.engine.set_talking(false);
                }
            }
        }
    }

    /// La siguiente combinación que se pulse hará `action`.
    pub fn learn_hotkey_for(&mut self, action: MouseAction, cx: &mut Context<Self>) {
        let again = self.tools.learning_for == Some(action);
        self.learn_hotkey(!again, cx);
        self.tools.learning_for = (!again).then_some(action);
    }

    pub fn clear_hotkeys_for(&mut self, action: MouseAction, cx: &mut Context<Self>) {
        self.config.hotkeys.retain(|h| h.action != action);
        self.apply_hotkeys(cx);
        self.settings_changed(cx);
    }

    pub fn learn_hotkey(&mut self, on: bool, cx: &mut Context<Self>) {
        self.tools.learning = on;
        self.tools.learning_for = None;
        self.tools.learn_taken = false;
        self.apply_hotkeys(cx);
        cx.notify();
    }

    pub fn set_hotkey_action(&mut self, keys: KeyCombo, action: MouseAction, cx: &mut Context<Self>) {
        if let Some(hotkey) = self.config.hotkeys.iter_mut().find(|h| h.keys == keys) {
            hotkey.action = action;
            // Al dejar de ser «pulsar para hablar» no llegará su suelta.
            self.engine.set_talking(false);
            self.apply_hotkeys(cx);
            self.settings_changed(cx);
        }
    }

    pub fn remove_hotkey(&mut self, keys: KeyCombo, cx: &mut Context<Self>) {
        self.config.hotkeys.retain(|h| h.keys != keys);
        self.engine.set_talking(false);
        self.apply_hotkeys(cx);
        self.settings_changed(cx);
    }

    // ----- repetición instantánea -----

    pub fn toggle_replay(&mut self, cx: &mut Context<Self>) {
        self.tools.replay_auto = false;
        if self.engine.is_replaying() {
            self.engine.stop_replay();
        } else {
            self.start_replay(cx);
        }
        self.tools.replaying = self.engine.is_replaying();
        cx.notify();
    }

    fn start_replay(&mut self, cx: &mut Context<Self>) {
        self.hide_chat_sample(cx);
        if let Err(e) = self.engine.start_replay(&self.config) {
            let title = tr("No se pudo activar la repetición", "Couldn't start instant replay");
            self.toast(Notification::error(format!("{e:#}")).title(title), cx);
        }
        self.tools.replaying = self.engine.is_replaying();
    }

    /// Guarda lo último que ha pasado. Si la repetición estaba parada, la activa.
    pub fn save_replay(&mut self, cx: &mut Context<Self>) {
        if self.tools.saving_replay {
            return;
        }
        if !self.engine.is_replaying() {
            self.start_replay(cx);
            if self.tools.replaying {
                let text = tr("Repetición activada: vuelve a pulsar para guardar.", "Instant replay is on: press again to save.");
                self.toast(Notification::info(text), cx);
            }
            cx.notify();
            return;
        }
        self.tools.saving_replay = true;
        let (engine, dir) = (self.engine.clone(), self.config.output.record_dir.clone());
        let saved = cx.background_spawn(async move { engine.save_replay(&dir) });
        cx.spawn(async move |this, cx| {
            let saved = saved.await;
            this.update(cx, |this, cx| {
                this.tools.saving_replay = false;
                let notification = match saved {
                    Ok(path) => Notification::success(path.file_name().unwrap_or_default().to_string_lossy().to_string())
                        .title(tr("Repetición guardada", "Replay saved"))
                        .on_click(move |_, _, cx| cx.reveal_path(&path)),
                    Err(e) => Notification::error(format!("{e:#}"))
                        .title(tr("No se pudo guardar la repetición", "Couldn't save the replay")),
                };
                this.toast(notification, cx);
            })
            .ok();
        })
        .detach();
    }

    pub fn set_replay_seconds(&mut self, seconds: u32, cx: &mut Context<Self>) {
        self.config.replay.seconds = seconds;
        self.engine.set_replay_seconds(seconds);
        self.settings_changed(cx);
    }

    // ----- escenas -----

    pub fn add_template(&mut self, template: SceneTemplate, cx: &mut Context<Self>) {
        let id = self.insert_template(template);
        self.config.active_scene = id;
        self.selected = None;
        self.scene_changed(cx);
    }

    fn insert_template(&mut self, template: SceneTemplate) -> u64 {
        let scene = template.build(&self.config);
        let id = scene.id;
        self.config.scenes.push(scene);
        if template == SceneTemplate::Break && self.break_scene().is_none() {
            self.config.break_scene = Some(id);
        }
        id
    }

    /// Escena de la pausa, si sigue existiendo.
    pub fn break_scene(&self) -> Option<u64> {
        self.config.break_scene.filter(|id| self.config.scenes.iter().any(|s| s.id == *id))
    }

    /// Entra en pausa (escena de descanso y micro silenciado) o vuelve a como estaba.
    pub fn toggle_break(&mut self, cx: &mut Context<Self>) {
        if let Some(before) = self.tools.on_break.take() {
            self.config.audio.mic_muted = before.mic_muted;
            // Si ya se ha cambiado de escena a mano, se respeta.
            let still_there = Some(self.config.active_scene) == self.break_scene();
            if still_there && self.config.scenes.iter().any(|s| s.id == before.scene) {
                self.select_scene(before.scene, cx);
            }
        } else {
            self.tools.on_break = Some(Break { scene: self.config.active_scene, mic_muted: self.config.audio.mic_muted });
            self.config.audio.mic_muted = true;
            let scene = self.break_scene().unwrap_or_else(|| self.insert_template(SceneTemplate::Break));
            self.select_scene(scene, cx);
        }
        self.audio_changed(cx);
    }

    pub fn add_auto_scene(&mut self, app: String, cx: &mut Context<Self>) {
        let rules = &mut self.config.auto_scenes.rules;
        if !app.is_empty() && !rules.iter().any(|r| r.app.eq_ignore_ascii_case(&app)) {
            rules.push(AutoSceneRule { app, scene: self.config.active_scene });
            self.settings_changed(cx);
        }
    }

    // ----- entradas de audio adicionales -----

    pub fn add_extra_audio(&mut self, name: String, kind: ExtraAudioKind, cx: &mut Context<Self>) {
        if !self.config.audio.extras.iter().any(|e| e.kind == kind) {
            self.config.audio.extras.push(ExtraAudio::new(name, kind));
            self.extras_changed(cx);
        }
    }

    pub fn remove_extra_audio(&mut self, id: u64, cx: &mut Context<Self>) {
        self.config.audio.extras.retain(|e| e.id != id);
        self.extras_changed(cx);
    }

    pub(super) fn extras_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_extra_sliders(cx);
        self.audio_changed(cx);
    }

    pub(super) fn sync_extra_sliders(&mut self, cx: &mut Context<Self>) {
        let extras: Vec<(u64, f32)> = self.config.audio.extras.iter().map(|e| (e.id, e.volume)).collect();
        self.tools.extra_sliders.retain(|id, _| extras.iter().any(|(e, _)| e == id));
        for (id, volume) in extras {
            if self.tools.extra_sliders.contains_key(&id) {
                continue;
            }
            let slider = cx.new(|_| SliderState::new().min(0.).max(1.5).step(0.01).default_value(volume));
            let sub = cx.subscribe(&slider, move |this: &mut Self, _, event: &SliderEvent, cx| {
                let (value, done) = match event {
                    SliderEvent::Change(v) => (v.start(), false),
                    SliderEvent::Release(v) => (v.start(), true),
                };
                if let Some(extra) = this.config.audio.extras.iter_mut().find(|e| e.id == id) {
                    extra.volume = value;
                }
                if done { this.audio_changed(cx) } else { this.audio_volume_dragging(cx) }
            });
            self.tools.extra_sliders.insert(id, (slider, sub));
        }
    }

    // ----- cada segundo -----

    /// Devuelve si ha cambiado algo que se vea.
    pub(super) fn tick_tools(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        // Sólo se mira qué hay en primer plano si algo lo usa.
        if (self.config.game_mode || self.config.auto_scenes.enabled || self.tools.gaming) && !cfg!(test) {
            let front = ::platform::capture::foreground().filter(|f| !f.own);
            changed |= self.set_gaming(self.config.game_mode && front.as_ref().is_some_and(|f| f.fullscreen));
            if let Some(front) = front {
                self.app_in_front(&front.app, cx);
            }
        }
        changed |= self.tick_replay(cx);
        changed |= self.tick_silent_mic();
        let live: Vec<u64> = match self.config.audio.extras.is_empty() {
            true => Vec::new(),
            false => self.engine.extra_levels().into_iter().filter(|(_, _, live)| *live).map(|(id, ..)| id).collect(),
        };
        if live != self.tools.extras_live {
            self.tools.extras_live = live;
            changed = true;
        }
        changed
    }

    fn set_gaming(&mut self, gaming: bool) -> bool {
        let changed = gaming != self.tools.gaming;
        if changed {
            self.tools.gaming = gaming;
            self.engine.set_gaming(gaming);
        }
        changed
    }

    /// Sólo al cambiar de aplicación: elegir otra escena a mano se respeta.
    pub fn app_in_front(&mut self, app: &str, cx: &mut Context<Self>) {
        if self.tools.front_app == app {
            return;
        }
        app.clone_into(&mut self.tools.front_app);
        if self.tools.on_break.is_some() {
            return;
        }
        if let Some(scene) = self.config.auto_scenes.scene_for(app)
            && self.config.scenes.iter().any(|s| s.id == scene)
        {
            self.select_scene(scene, cx);
        }
    }

    fn tick_replay(&mut self, cx: &mut Context<Self>) -> bool {
        let on_air = self.engine.is_streaming() || self.engine.is_recording();
        if on_air != self.tools.was_on_air {
            self.tools.was_on_air = on_air;
            if on_air && self.config.replay.auto && !self.engine.is_replaying() {
                self.start_replay(cx);
                self.tools.replay_auto = self.tools.replaying;
            } else if !on_air && std::mem::take(&mut self.tools.replay_auto) {
                self.engine.stop_replay();
            }
        }
        let replaying = self.engine.is_replaying();
        std::mem::replace(&mut self.tools.replaying, replaying) != replaying
    }

    fn tick_silent_mic(&mut self) -> bool {
        let audio = &self.config.audio;
        let watching =
            self.tools.was_on_air && audio.mic_enabled && audio.mic_muted && self.tools.on_break.is_none();
        let talking = watching && self.engine.take_silent_mic_peak() > TALKING_PEAK;
        self.tools.talking_secs = match (watching, talking) {
            (false, _) => 0,
            (_, true) => (self.tools.talking_secs + 1).min(TALKING_SECS * 2),
            (_, false) => self.tools.talking_secs.saturating_sub(1),
        };
        // Con margen, para que el aviso no parpadee entre palabras.
        let shown = if self.tools.talking_muted { self.tools.talking_secs > 0 } else { self.tools.talking_secs >= TALKING_SECS };
        std::mem::replace(&mut self.tools.talking_muted, shown) != shown
    }
}
