//! Núcleo del motor: hilo de composición, sesiones de codificación y salidas.
//!
//! Hay hasta dos lienzos: el principal y, opcionalmente, uno vertical con sus
//! propias posiciones de fuentes. Cada lienzo que se emite (o se graba) tiene
//! su codificador y su reparto a destinos; el audio se codifica una sola vez y
//! va a todos (salvo a los que lo piden a otra frecuencia).

use super::audio::{AudioInput, Mixer, SAMPLE_RATE};
use super::capture::{CaptureKey, FrameSlot, MaskedSlot};
use super::compositor::{Compositor, GpuResources, SourceFrame, Target};
use super::enhanced::{EnhancedState, Interleaver};
use super::flv::{self, MediaPacket, StreamInfo};
use super::gpu::{EncoderStatus, GpuSampler, GpuStats, Renderer};
use super::media::VideoControl;
use super::output::{BroadcastOptions, Broadcaster, DestState, Headers, OutputWorkers, QueueSample};
use super::recorder::Recorder;
use super::replay::ReplayBuffer;
use super::segment::Segmenter;
use super::sys::PixelBuffer;
use super::video_encoder::{FrameTick, KeyframeNeed, KeyframeRequester, VideoEncoder, VideoEncoderConfig};
use crate::config::{
    AudioInputId, AudioSettings, Canvas, Config, CountdownState, Destination, EncoderKind, ExtraAudioKind, H264Profile, RateControl, Scene, Sound, Source,
    SourceKind, TransitionKind, TransitionSettings, VideoSettings,
};
use crate::i18n::tr;
use anyhow::{Result, bail};
use parking_lot::{Mutex, RwLock};
use std::any::Any;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

mod enhanced_session;
mod render_loop;
use render_loop::compositor_loop;

#[cfg(test)]
pub(crate) use enhanced_session::tests::fake_server;

/// Tiempo grabado, sin las pausas.
#[derive(Clone, Copy)]
struct RecordClock {
    started: Instant,
    paused_at: Option<Instant>,
    paused: Duration,
}

impl RecordClock {
    fn start() -> Self {
        Self { started: Instant::now(), paused_at: None, paused: Duration::ZERO }
    }

    fn set_paused(&mut self, paused: bool) {
        match (paused, self.paused_at) {
            (true, None) => self.paused_at = Some(Instant::now()),
            (false, Some(at)) => {
                self.paused += at.elapsed();
                self.paused_at = None;
            }
            _ => {}
        }
    }

    fn elapsed(&self) -> Duration {
        self.paused_at.unwrap_or_else(Instant::now).saturating_duration_since(self.started).saturating_sub(self.paused)
    }
}

/// Recibe los paquetes codificados de un lienzo y los reparte a directo y grabación.
#[derive(Default)]
struct Hub {
    interleaver: Option<Mutex<Interleaver>>,
    headers: Mutex<Headers>,
    broadcaster: RwLock<Option<Broadcaster>>,
    recorder: RwLock<Option<Recorder>>,
    replay: RwLock<Option<ReplayBuffer>>,
}

impl Hub {
    fn push(&self, pkt: &MediaPacket) {
        if let Some(interleaver) = &self.interleaver
            && pkt.kind != flv::PacketKind::Script
        {
            // Se conserva el orden también cuando AAC y Media Foundation llaman desde hilos distintos.
            let mut interleaver = interleaver.lock();
            let late_video = |track| {
                if let Some(output) = self.broadcaster.read().as_ref() {
                    output.late_video(track);
                }
            };
            interleaver.push_with(pkt.clone(), Instant::now(), late_video, |ready| self.forward(&ready));
        } else {
            self.forward(pkt);
        }
    }

    fn forward(&self, pkt: &MediaPacket) {
        if pkt.header {
            self.headers.lock().update(pkt);
        }
        if let Some(b) = self.broadcaster.read().as_ref() {
            b.push(pkt);
        }
        if let Some(r) = self.recorder.read().as_ref() {
            r.push(pkt);
        }
        if let Some(replay) = self.replay.read().as_ref() {
            replay.push(pkt);
        }
    }

    fn idle(&self) -> bool {
        self.broadcaster.read().is_none() && self.recorder.read().is_none() && self.replay.read().is_none()
    }

    /// Tras instalar un reparto o una grabación con una copia de las cabeceras:
    /// le pasa las que llegaron entre la copia y la instalación. Sin esto, un
    /// destino o un MP4 podían quedarse sin la del vídeo para siempre.
    fn sync_headers(&self) {
        // Copia fuera del cerrojo: `add_regular_destination` toma los dos al revés.
        let headers = self.headers.lock().clone();
        if let Some(b) = self.broadcaster.read().as_ref() {
            b.adopt_headers(&headers);
        }
        if let Some(r) = self.recorder.read().as_ref() {
            // La grabación conserva la primera cabecera de cada tipo e ignora las repetidas.
            for pkt in headers.video.iter().chain(&headers.audio) {
                r.push(pkt);
            }
        }
    }
}

/// Reparte el audio (codificado una vez) a los lienzos que están en marcha.
#[derive(Default)]
struct AudioFanout {
    hubs: RwLock<Vec<Arc<Hub>>>,
    /// Cabecera AAC: la necesita cualquier lienzo que arranque más tarde.
    header: Mutex<Option<MediaPacket>>,
}

impl AudioFanout {
    fn push(&self, pkt: MediaPacket) {
        if pkt.track != 0 {
            // A otra frecuencia: sólo para los destinos que la piden, nunca para la
            // grabación ni para Enhanced Broadcasting.
            for hub in self.hubs.read().iter().filter(|h| h.interleaver.is_none()) {
                if let Some(b) = hub.broadcaster.read().as_ref() {
                    b.push(&pkt);
                }
            }
            return;
        }
        if pkt.header {
            *self.header.lock() = Some(pkt.clone());
        }
        for hub in self.hubs.read().iter() {
            hub.push(&pkt);
        }
    }

    fn add(&self, hub: &Arc<Hub>) {
        let mut hubs = self.hubs.write();
        if let Some(header) = self.header.lock().clone() {
            hub.push(&header);
        }
        hubs.push(hub.clone());
    }

    fn remove(&self, hub: &Arc<Hub>) {
        self.hubs.write().retain(|h| !Arc::ptr_eq(h, hub));
    }
}

/// Codificador y reparto de un lienzo.
struct Pipeline {
    encoder: Arc<VideoEncoder>,
    kind: EncoderKind,
    hub: Arc<Hub>,
    info: SessionInfo,
    /// Bitrate dinámico (`None` si está desactivado).
    governor: Option<Mutex<Governor>>,
}

impl Pipeline {
    /// Abre el codificador de `cfg` volcando en un reparto nuevo, que ya lleva
    /// los metadatos del flujo. Abrirlo y precalentarlo tarda: se hace fuera de
    /// `session.lock()` para no bloquear las estadísticas de la interfaz.
    ///
    /// El codificador por hardware depende de la GPU (y NVIDIA limita las sesiones a
    /// la vez). Si falta el pedido se usa el siguiente que haya, HEVC → H.264 →
    /// software, en vez de quedarse sin emitir o sin grabar.
    fn open(cfg: &VideoEncoderConfig, audio_kbps: u32, governed: bool) -> Result<Self> {
        let error = match Self::open_exact(cfg, audio_kbps, governed) {
            Err(error) => error,
            opened => return opened,
        };
        let next = match cfg.kind {
            EncoderKind::HevcHardware => EncoderKind::H264Hardware,
            EncoderKind::H264Hardware => EncoderKind::H264Software,
            EncoderKind::H264Software => return Err(error),
        };
        log::warn!("{error:#}; se usa {}", next.label());
        let mut pipeline = Self::open(&VideoEncoderConfig { kind: next, ..cfg.clone() }, audio_kbps, governed)?;
        if next == EncoderKind::H264Software {
            // Para el diagnóstico sigue siendo el de hardware, que va por CPU sin pedirlo.
            pipeline.kind = EncoderKind::H264Hardware;
        }
        Ok(pipeline)
    }

    fn open_exact(cfg: &VideoEncoderConfig, audio_kbps: u32, governed: bool) -> Result<Self> {
        let info = SessionInfo {
            width: cfg.width,
            height: cfg.height,
            fps: cfg.fps,
            video_kbps: cfg.bitrate_kbps,
            audio_kbps,
            hevc: cfg.kind.is_hevc(),
        };
        let hub = Arc::new(Hub::default());
        hub.push(&flv::metadata_packet(&info.stream_info()));
        let sink_hub = hub.clone();
        let encoder = Arc::new(VideoEncoder::new(cfg, Box::new(move |pkt| sink_hub.push(&pkt)))?);
        let governor = governed.then(|| Mutex::new(Governor::new(cfg.bitrate_kbps, 1)));
        Ok(Self { encoder, kind: cfg.kind, hub, info, governor })
    }
}

struct Session {
    /// Por lienzo: [principal, vertical].
    pipelines: [Option<Pipeline>; 2],
    /// Codificador propio para grabación local cuando no reutiliza el de emisión.
    recording: Option<Pipeline>,
    /// Twitch Enhanced Broadcasting: sus calidades y su conexión.
    enhanced: Option<enhanced_session::Enhanced>,
    audio: Arc<AudioFanout>,
    started: Instant,
}

fn ix(canvas: Canvas) -> usize {
    match canvas {
        Canvas::Main => 0,
        Canvas::Vertical => 1,
    }
}

#[derive(Clone)]
struct SessionInfo {
    width: u32,
    height: u32,
    fps: u32,
    video_kbps: u32,
    audio_kbps: u32,
    hevc: bool,
}

impl SessionInfo {
    fn stream_info(&self) -> StreamInfo {
        StreamInfo {
            width: self.width,
            height: self.height,
            fps: self.fps,
            video_kbps: self.video_kbps,
            audio_kbps: self.audio_kbps,
            hevc: self.hevc,
        }
    }
}

#[derive(Clone)]
struct CaptureSlot {
    raw: Arc<FrameSlot>,
    mask: Option<Arc<MaskedSlot>>,
}

impl CaptureSlot {
    fn generation(&self) -> (u64, u64) {
        let masked = self.mask.as_ref().map_or(0, |m| m.generation());
        if masked == 0 { (self.raw.generation(), 0) } else { (0, masked) }
    }

    fn frame(&self) -> Option<SourceFrame> {
        if let Some((frame, person, stamp)) = self.mask.as_ref().and_then(|m| m.get()) {
            return Some(SourceFrame { frame, person: Some(person), stamp });
        }
        self.raw.stamped().map(|(frame, stamp)| SourceFrame { frame, person: None, stamp })
    }
}

type CaptureSlots = HashMap<CaptureKey, CaptureSlot>;

/// Sesión de una captura que se está reabriendo (ver `Inner::reopen_capture`).
struct Reopening;

struct CaptureEntry {
    slot: Arc<FrameSlot>,
    /// Sólo en vídeos: silencio y bucle, que se ajustan sin reiniciar.
    video: Option<Arc<VideoControl>>,
    /// Sólo mientras alguna fuente visible de esta captura quita el fondo.
    segmenter: Option<Segmenter>,
    _session: Arc<dyn Any + Send + Sync>,
}

/// Cambio de escena en curso.
struct Transition {
    from: Arc<Scene>,
    start: Instant,
    duration: Duration,
    kind: TransitionKind,
}

#[derive(Clone, Debug, Default)]
pub struct DestStats {
    pub id: u64,
    pub state: Option<DestState>,
    pub kbps: u32,
    pub dropped_frames: u64,
    /// Fotogramas de vídeo que llegaron a este destino (enviados + descartados).
    pub total_frames: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Levels {
    pub mic: (f32, f32),
    pub system: (f32, f32),
    pub master: (f32, f32),
    pub mic_live: bool,
    pub system_live: bool,
    /// El micrófono llega recortado del dispositivo (ver `AudioInput::clipping`).
    pub mic_clipping: bool,
}

/// Bitrate de vídeo de un lienzo en marcha: el configurado y el que usa ahora
/// (menor si el bitrate dinámico lo ha bajado por congestión).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanvasBitrate {
    pub canvas: Canvas,
    pub current: u32,
    pub target: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub render_fps: f32,
    pub streaming: bool,
    pub recording: bool,
    pub stream_secs: u64,
    /// Sin contar las pausas.
    pub record_secs: u64,
    pub record_paused: bool,
    pub frames_encoded: u64,
    pub frames_lagged: u64,
    /// Frames que el codificador no pudo procesar.
    pub frames_failed: u64,
    pub total_kbps: u32,
    pub dests: Vec<DestStats>,
    pub bitrates: Vec<CanvasBitrate>,
    pub record_bytes: u64,
    pub record_error: Option<String>,
    pub cpu_percent: f32,
    pub mem_mb: f32,
    pub gpu: GpuStats,
    /// Codificadores activos (uno por lienzo que emite o graba, más las
    /// calidades de Twitch Enhanced Broadcasting).
    pub encoders: Vec<EncoderStatus>,
    /// Twitch Enhanced Broadcasting en la emisión en curso.
    pub enhanced: Option<EnhancedState>,
}

impl Stats {
    /// Cuenta los frames fallidos de un codificador y lo añade a la lista.
    /// Los codificados se cuentan aparte: cada sesión los suma a su manera.
    fn add_encoder(&mut self, canvas: Canvas, kind: EncoderKind, encoder: &VideoEncoder, detail: Option<String>) {
        self.frames_failed += encoder.frames_failed();
        self.encoders.push(EncoderStatus { canvas, kind, hardware: encoder.hardware(), detail });
    }

    /// Estado y bitrate de cada destino de un reparto.
    fn add_destinations(&mut self, broadcaster: &Broadcaster) {
        for status in broadcaster.statuses() {
            let kbps = status.kbps.load(Ordering::Relaxed);
            self.total_kbps += kbps;
            self.dests.push(DestStats {
                id: status.id,
                state: Some(status.state()),
                kbps,
                dropped_frames: status.dropped_frames.load(Ordering::Relaxed),
                total_frames: status.total_frames.load(Ordering::Relaxed),
            });
        }
    }
}

/// Estado de la imagen de una fuente antes de emitir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameHealth {
    /// Todavía no ha llegado ningún frame (permiso denegado, dispositivo ocupado…).
    Missing,
    /// La imagen es negra.
    Black,
    Ok,
}

/// Se publica al cambiar los codificadores. El hilo de composición sólo lee
/// esta instantánea mientras se prepara otra sesión de Media Foundation.
struct RenderSession {
    encoders: enhanced_session::CanvasEncoders,
    started: Instant,
}

struct Inner {
    scene: Mutex<Arc<Scene>>,
    scene_version: AtomicU64,
    video: Mutex<VideoSettings>,
    /// Tamaño del lienzo vertical (`None`: desactivado).
    vertical: Mutex<Option<(u32, u32)>>,
    transition: Mutex<TransitionSettings>,
    active_transition: Mutex<Option<Transition>>,
    /// Lienzos que muestra el preview (por índice de lienzo).
    preview_canvases: Mutex<[bool; 2]>,
    /// Alguien usa los frames (preview visible, emisión o grabación).
    consuming: Arc<AtomicBool>,
    captures: Mutex<HashMap<CaptureKey, CaptureEntry>>,
    /// Pantallas, ventanas y cámaras visibles en las demás escenas. En directo
    /// (o grabando) siguen abiertas: al cambiar de escena ya tienen imagen.
    standby: Mutex<Vec<CaptureKey>>,
    capture_slots: Mutex<Arc<CaptureSlots>>,
    /// Sonido de las fuentes de navegador (una sola entrada del mezclador:
    /// todas las páginas comparten el proceso del navegador) y su captura.
    browser_audio: Mutex<Option<(Arc<AudioInput>, platform::web::PageAudio)>>,
    audio_sessions: Mutex<AudioSessions>,
    /// Último preview de cada lienzo.
    preview: Mutex<[Option<PixelBuffer>; 2]>,
    /// Tamaño en pantalla del preview de cada lienzo.
    preview_size: Mutex<[(u32, u32); 2]>,
    /// Mensaje del chat que muestran las fuentes «Chat individual».
    chat_highlight: Mutex<Option<Arc<crate::config::ChatHighlight>>>,
    /// Alerta que muestran las fuentes «Alertas de Twitch».
    twitch_alert: Mutex<Option<Arc<crate::config::TwitchAlert>>>,
    /// Últimos mensajes, para las fuentes «Chat».
    chat_messages: Mutex<Arc<Vec<crate::config::ChatMessage>>>,
    /// Última vez (ns) que la UI pintó el preview; si deja de pintarse (ventana
    /// oculta, pantalla bloqueada) el motor deja de renderizarlo.
    preview_seen_ns: AtomicU64,
    /// La ventana no tiene el foco: en modo ahorro el preview va más despacio.
    preview_background: std::sync::atomic::AtomicBool,
    /// Hay un juego a pantalla completa (ver `set_gaming`).
    gaming: std::sync::atomic::AtomicBool,
    preview_tx: async_channel::Sender<()>,
    native_sizes: Mutex<HashMap<u64, (f32, f32)>>,
    /// Dónde está el mensaje del chat en cada lienzo (ver `Compositor::chat_rect`).
    chat_rects: Mutex<[Option<(f32, f32, f32, f32)>; 2]>,
    mixer: Arc<Mixer>,
    /// Serializa la creación y precalentamiento de codificadores fuera de `session.lock()`
    /// para que `Engine::stats()` en la UI nunca espere a Media Foundation.
    pipeline_init: Mutex<()>,
    session: Mutex<Option<Session>>,
    render_session: Mutex<Option<Arc<RenderSession>>>,
    output_workers: OutputWorkers,
    stream_started: Mutex<Option<Instant>>,
    record_started: Mutex<Option<RecordClock>>,
    last_record_path: Mutex<Option<PathBuf>>,
    last_record_error: Mutex<Arc<Mutex<Option<String>>>>,
    render_fps_x100: AtomicU32,
    frames_lagged: AtomicU64,
    running: AtomicBool,
    cpu: Mutex<CpuSampler>,
    gpu: Mutex<GpuSampler>,
    /// Con qué compone el compositor (lo actualiza su hilo).
    renderer: Mutex<Renderer>,
    enhanced: enhanced_session::Shared,
}

#[derive(Default)]
struct AudioSessions {
    mic: Option<(Option<String>, Arc<dyn Any + Send + Sync>)>,
    system: Option<Arc<dyn Any + Send + Sync>>,
    extras: HashMap<u64, ExtraSession>,
}

/// Captura de una entrada adicional del mezclador. Al soltarla se cierra.
struct ExtraSession {
    kind: ExtraAudioKind,
    input: Arc<AudioInput>,
    _session: Option<Arc<dyn Any + Send + Sync>>,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

/// ¿Se ve la fuente en algún lienzo activo?
fn shown(source: &Source, vertical: bool) -> bool {
    source.visible || (vertical && source.layout(Canvas::Vertical).visible)
}

fn drawable(source: &Source, canvas: Canvas) -> bool {
    let layout = source.layout(canvas);
    layout.visible && source.opacity > 0.001 && layout.w >= 1.0 && layout.h >= 1.0
}

/// Capturas que conviene tener abiertas en directo aunque no se vean: las que
/// tardan en dar su primera imagen (abrir una pantalla o una cámara lleva de
/// 0,2 a 1 s, más que una transición). Los vídeos y las páginas no: sonarían o
/// gastarían CPU sin verse.
fn standby_captures(scenes: &[Scene], vertical: bool) -> Vec<CaptureKey> {
    let mut keys = Vec::new();
    for source in scenes.iter().flat_map(|s| &s.sources).filter(|s| shown(s, vertical)) {
        let warm = matches!(source.kind, SourceKind::Display { .. } | SourceKind::Window { .. } | SourceKind::Camera { .. });
        if let Some(key) = CaptureKey::for_source(&source.kind).filter(|k| warm && !keys.contains(k)) {
            keys.push(key);
        }
    }
    keys
}

impl Inner {
    /// Llamar con el cerrojo de sesión tomado para publicar los cambios en orden.
    fn publish_encoders(&self, session: Option<&Session>) {
        let next = session.filter(|s| !s.is_empty()).map(|s| Arc::new(RenderSession {
            encoders: s.canvas_encoders(),
            started: s.started,
        }));
        let previous = std::mem::replace(&mut *self.render_session.lock(), next);
        // El último Arc puede drenar Media Foundation al soltarse, fuera del cerrojo de render.
        drop(previous);
    }

    /// Cambia el tamaño del lienzo vertical (`None`: desactivado). `true` si
    /// cambió: quien llama decide cuándo resincronizar capturas y recomponer.
    fn set_vertical_size(&self, size: Option<(u32, u32)>) -> bool {
        let mut current = self.vertical.lock();
        if *current == size {
            return false;
        }
        *current = size;
        true
    }

    /// Vuelve a abrir la captura `key` conservando su hueco de frames: la fuente
    /// sigue mostrando la última imagen hasta que llegue la primera nueva. La
    /// anterior se cierra antes (en otro hilo: cerrarla bloquea un rato), por si
    /// el dispositivo no admite dos sesiones a la vez.
    fn reopen_capture(self: &Arc<Self>, key: &CaptureKey) {
        let old = {
            let mut captures = self.captures.lock();
            let Some(entry) = captures.get_mut(key) else { return };
            std::mem::replace(&mut entry._session, Arc::new(Reopening))
        };
        let inner = Arc::downgrade(self);
        let key = key.clone();
        platform::process::spawn_detached("signalframe-reopen", move || {
            drop(old);
            let Some(inner) = inner.upgrade() else { return };
            let video = inner.video.lock().clone();
            let mut captures = inner.captures.lock();
            // Si entretanto la escena dejó de necesitarla (o se volvió a crear), nada que hacer.
            let Some(entry) = captures.get_mut(&key) else { return };
            if entry._session.downcast_ref::<Reopening>().is_none() {
                return;
            }
            entry._session = super::start_capture(&key, entry.slot.clone(), &video, entry.video.clone(), &inner.consuming);
        });
    }

    /// Arranca las capturas que necesitan la escena (y la saliente, durante una
    /// transición) y suelta las demás. Lo mismo con la segmentación de personas.
    fn sync_captures(&self) {
        let scene = self.scene.lock().clone();
        let from = self.active_transition.lock().as_ref().map(|t| t.from.clone());
        let video = self.video.lock().clone();
        let vertical = self.vertical.lock().is_some();
        let sources: Vec<&Source> = scene
            .sources
            .iter()
            .chain(from.iter().flat_map(|s| s.sources.iter()))
            .filter(|s| shown(s, vertical))
            .collect();
        let mut needed: Vec<CaptureKey> = sources.iter().filter_map(|s| CaptureKey::for_source(&s.kind)).collect();
        let foreground = needed.len();
        if self.stream_started.lock().is_some() || self.record_started.lock().is_some() {
            for key in self.standby.lock().iter() {
                if !needed.contains(key) {
                    needed.push(key.clone());
                }
            }
        }
        // Captura → calidad del recorte (rápida sólo si todas sus fuentes la piden).
        let mut segmented: HashMap<CaptureKey, bool> = HashMap::new();
        for source in sources.iter().filter(|s| s.effects.remove_background && s.kind.supports_background_removal()) {
            if let Some(key) = CaptureKey::for_source(&source.kind) {
                let fast = segmented.entry(key).or_insert(true);
                *fast &= source.effects.fast_cutout;
            }
        }
        let mut captures = self.captures.lock();
        let unused: Vec<CaptureKey> = captures.keys().filter(|key| !needed.contains(key)).cloned().collect();
        let removed: Vec<CaptureEntry> = unused.iter().filter_map(|key| captures.remove(key)).collect();
        if !removed.is_empty() {
            // Cerrar una cámara o una captura puede tardar: nunca en el hilo de
            // composición (al acabar una transición) ni en el de la interfaz.
            platform::process::spawn_detached("signalframe-close-capture", move || drop(removed));
        }
        for (index, key) in needed.into_iter().enumerate() {
            let standby = index >= foreground;
            if let Some(entry) = captures.get(&key) {
                entry.slot.standby.store(standby, Ordering::Relaxed);
                continue;
            }
            let slot = Arc::new(FrameSlot::default());
            slot.standby.store(standby, Ordering::Relaxed);
            let control = matches!(key, CaptureKey::Video(_)).then(|| {
                let control = Arc::new(VideoControl::default());
                self.mixer.add_input(&control.audio);
                control
            });
            let session = super::start_capture(&key, slot.clone(), &video, control.clone(), &self.consuming);
            captures.insert(key, CaptureEntry { slot, video: control, segmenter: None, _session: session });
        }
        for (key, entry) in captures.iter_mut() {
            let wanted = segmented.get(key).copied();
            if entry.segmenter.as_ref().map(|s| s.fast) != wanted {
                entry.segmenter = wanted.map(|fast| Segmenter::start(entry.slot.clone(), fast, self.consuming.clone()));
            }
        }
        // Varias fuentes pueden compartir un vídeo: suena si alguna no está
        // silenciada y se repite si alguna lo pide.
        for (key, entry) in captures.iter() {
            let (CaptureKey::Video(path), Some(control)) = (key, &entry.video) else { continue };
            let (mut muted, mut looping) = (true, false);
            for source in &sources {
                if let SourceKind::Video { path: p, looping: l, muted: m } = &source.kind
                    && p == path
                {
                    muted &= *m;
                    looping |= *l;
                }
            }
            control.audio.set_muted(muted);
            control.looping.store(looping, Ordering::Relaxed);
        }
        // Las páginas suenan si alguna fuente de navegador que se ve no está
        // silenciada (las de otras escenas abiertas en directo, no).
        let mut browser_audio = self.browser_audio.lock();
        if captures.keys().any(|key| matches!(key, CaptureKey::Browser(_))) {
            let (input, _) = browser_audio.get_or_insert_with(|| {
                let input = Arc::new(AudioInput::default());
                self.mixer.add_input(&input);
                let tap = super::devices::page_audio(input.clone());
                (input, tap)
            });
            input.set_muted(!sources.iter().any(|s| matches!(&s.kind, SourceKind::Browser(b) if !b.muted)));
        } else {
            *browser_audio = None;
        }
        drop(browser_audio);
        // El render lee una instantánea inmutable, incluso mientras se abre una captura nueva.
        *self.capture_slots.lock() = Arc::new(captures.iter().map(|(key, entry)| {
            (key.clone(), CaptureSlot { raw: entry.slot.clone(), mask: entry.segmenter.as_ref().map(|s| s.output.clone()) })
        }).collect());
    }

    /// Progreso de la transición en curso. Si acaba de terminar, la quita y
    /// devuelve `ended = true`.
    fn transition_progress(&self) -> (Option<(Arc<Scene>, f32, TransitionKind)>, bool) {
        let mut active = self.active_transition.lock();
        let Some(transition) = active.as_ref() else { return (None, false) };
        let t = transition.start.elapsed().as_secs_f32() / transition.duration.as_secs_f32().max(0.001);
        if t >= 1.0 {
            *active = None;
            return (None, true);
        }
        (Some((transition.from.clone(), t, transition.kind)), false)
    }
}

impl Engine {
    /// Crea el motor y arranca el hilo de composición. Devuelve también el canal
    /// que avisa a la UI de que hay un frame de preview nuevo.
    pub fn new(config: &Config) -> (Self, async_channel::Receiver<()>) {
        let (preview_tx, preview_rx) = async_channel::bounded(1);
        let vertical = config.vertical.enabled.then_some((config.vertical.width, config.vertical.height));
        let inner = Arc::new(Inner {
            scene: Mutex::new(Arc::new(config.active_scene().clone())),
            scene_version: AtomicU64::new(1),
            video: Mutex::new(config.video.clone()),
            vertical: Mutex::new(vertical),
            transition: Mutex::new(config.transition),
            active_transition: Mutex::new(None),
            preview_canvases: Mutex::new([true, false]),
            consuming: Arc::new(AtomicBool::new(true)),
            captures: Mutex::new(HashMap::new()),
            standby: Mutex::new(standby_captures(&config.scenes, vertical.is_some())),
            capture_slots: Mutex::default(),
            browser_audio: Mutex::new(None),
            audio_sessions: Mutex::new(AudioSessions::default()),
            preview: Mutex::new([None, None]),
            preview_size: Mutex::new([(960, 540), (540, 960)]),
            chat_highlight: Mutex::new(None),
            twitch_alert: Mutex::new(None),
            chat_messages: Mutex::default(),
            preview_seen_ns: AtomicU64::new(super::sys::now_ns()),
            preview_background: Default::default(),
            gaming: Default::default(),
            preview_tx,
            native_sizes: Mutex::new(HashMap::new()),
            chat_rects: Mutex::default(),
            mixer: Mixer::start(),
            pipeline_init: Mutex::new(()),
            session: Mutex::new(None),
            render_session: Mutex::new(None),
            output_workers: OutputWorkers::default(),
            stream_started: Mutex::new(None),
            record_started: Mutex::new(None),
            last_record_path: Mutex::new(None),
            last_record_error: Default::default(),
            render_fps_x100: AtomicU32::new(0),
            frames_lagged: AtomicU64::new(0),
            running: AtomicBool::new(true),
            cpu: Mutex::new(CpuSampler::default()),
            gpu: Mutex::new(GpuSampler::default()),
            renderer: Mutex::new(Renderer::Pending),
            enhanced: enhanced_session::Shared::default(),
        });
        // Media Foundation puede tardar en aplicar un bitrate. El compositor sólo
        // avisa al hilo de control y nunca espera a que termine ese ajuste.
        let (adapt_tx, adapt_rx) = crossbeam_channel::bounded(1);
        let weak = Arc::downgrade(&inner);
        std::thread::Builder::new()
            .name("signalframe-bitrate".into())
            .spawn(move || {
                let mut next_revive = Instant::now();
                while adapt_rx.recv().is_ok() {
                    let Some(inner) = weak.upgrade() else { break };
                    let now = Instant::now();
                    adapt_bitrate(&inner, now);
                    if now >= next_revive {
                        next_revive = now + Duration::from_secs(1);
                        Engine { inner }.revive_enhanced();
                    }
                }
            })
            .expect("spawn bitrate thread");
        let weak = Arc::downgrade(&inner);
        std::thread::Builder::new()
            .name("signalframe-compositor".into())
            .spawn(move || compositor_loop(weak, adapt_tx))
            .expect("spawn compositor thread");
        let engine = Self { inner };
        engine.inner.sync_captures();
        engine.apply_audio(&config.audio);
        (engine, preview_rx)
    }

    pub fn mixer(&self) -> &Arc<Mixer> {
        &self.inner.mixer
    }

    // ----- escena y captura -----

    /// Últimos mensajes del chat, en orden, para las fuentes «Chat».
    pub fn set_chat_messages(&self, messages: Vec<crate::config::ChatMessage>) {
        *self.inner.chat_messages.lock() = Arc::new(messages);
    }

    pub fn wants_chat_feed(&self) -> bool {
        let vertical = self.inner.vertical.lock().is_some();
        let wanted = |scene: &Scene| scene.sources.iter().any(|s| {
            matches!(s.kind, SourceKind::ChatFeed(_)) && (drawable(s, Canvas::Main) || (vertical && drawable(s, Canvas::Vertical)))
        });
        wanted(&self.inner.scene.lock()) || self.inner.active_transition.lock().as_ref().is_some_and(|t| wanted(&t.from))
    }

    pub fn chat_messages(&self) -> Arc<Vec<crate::config::ChatMessage>> {
        self.inner.chat_messages.lock().clone()
    }

    /// Muestra (o quita) un mensaje del chat en las fuentes «Chat individual».
    pub fn set_chat_highlight(&self, chat: Option<crate::config::ChatHighlight>) {
        *self.inner.chat_highlight.lock() = chat.map(Arc::new);
        self.inner.scene_version.fetch_add(1, Ordering::Release);
    }

    /// Muestra (o quita) una alerta en las fuentes «Alertas de Twitch»: sólo la
    /// reciben los codificadores de Twitch (y el preview).
    pub fn set_twitch_alert(&self, alert: Option<crate::config::TwitchAlert>) {
        *self.inner.twitch_alert.lock() = alert.map(Arc::new);
        self.inner.scene_version.fetch_add(1, Ordering::Release);
    }

    /// Cambia la escena. Si es otra escena (no una edición de la misma), el
    /// cambio se hace con la transición configurada.
    pub fn set_scene(&self, scene: &Scene) {
        let next = Arc::new(scene.clone());
        {
            let mut current = self.inner.scene.lock();
            if current.id != next.id {
                let settings = *self.inner.transition.lock();
                let duration = settings.duration();
                *self.inner.active_transition.lock() = (!duration.is_zero()).then(|| Transition {
                    from: current.clone(),
                    start: Instant::now(),
                    duration,
                    kind: settings.kind,
                });
            }
            *current = next;
        }
        self.inner.scene_version.fetch_add(1, Ordering::Release);
        self.inner.sync_captures();
    }

    /// Todas las escenas. En directo, sus pantallas, ventanas y cámaras siguen
    /// abiertas (ver `standby_captures`); se aplica en el siguiente `set_scene`.
    pub fn set_scenes(&self, scenes: &[Scene]) {
        let vertical = self.inner.vertical.lock().is_some();
        *self.inner.standby.lock() = standby_captures(scenes, vertical);
    }

    /// Un arrastre sólo cambia la geometría. Los lectores conservan su escena
    /// y varios movimientos entre dos fotogramas pueden editar la misma copia.
    pub fn set_source_geometry(&self, id: u64, canvas: Canvas, rect: crate::config::Rect, crop: crate::config::Crop) {
        let mut scene = self.inner.scene.lock();
        if let Some(source) = Arc::make_mut(&mut scene).sources.iter_mut().find(|s| s.id == id) {
            source.set_geometry(canvas, rect, crop);
        }
    }

    pub fn set_transition(&self, transition: TransitionSettings) {
        *self.inner.transition.lock() = transition;
    }

    /// ¿Hay una transición en curso? (Para pruebas e interfaz.)
    pub fn in_transition(&self) -> bool {
        self.inner.active_transition.lock().is_some()
    }

    /// Cambia resolución/fps. Se ignora el tamaño mientras hay una sesión activa.
    pub fn set_video(&self, video: &VideoSettings) {
        let live = self.inner.session.lock().is_some() || self.is_streaming() || self.is_recording();
        let mut current = self.inner.video.lock();
        let mut next = video.clone();
        if live {
            next.width = current.width;
            next.height = current.height;
            next.fps = current.fps;
        }
        let restart_captures = (current.width, current.height, current.fps) != (next.width, next.height, next.fps);
        *current = next;
        drop(current);
        self.inner.scene_version.fetch_add(1, Ordering::Release);
        if restart_captures {
            let old: Vec<_> = self.inner.captures.lock().drain().map(|(_, v)| v).collect();
            if !old.is_empty() {
                platform::process::spawn_detached("signalframe-close-capture", move || drop(old));
            }
            self.inner.sync_captures();
        }
    }

    /// Activa (con su tamaño) o desactiva el lienzo vertical. Mientras se emite
    /// en vertical, el tamaño no cambia.
    pub fn set_vertical(&self, size: Option<(u32, u32)>) {
        let vertical_live = self.inner.session.lock().as_ref().is_some_and(|s| {
            s.pipelines[1].is_some() || s.enhanced.as_ref().is_some_and(|e| e.uses_vertical())
        });
        if vertical_live {
            return;
        }
        if self.inner.set_vertical_size(size) {
            self.inner.scene_version.fetch_add(1, Ordering::Release);
            self.inner.sync_captures();
        }
    }

    /// Lienzos que se ven en el preview (al menos uno; sin ninguno, el principal).
    pub fn set_preview_canvases(&self, canvases: &[Canvas]) {
        let mut wanted = [false; 2];
        for canvas in canvases {
            wanted[ix(*canvas)] = true;
        }
        if wanted == [false; 2] {
            wanted[ix(Canvas::Main)] = true;
        }
        let mut current = self.inner.preview_canvases.lock();
        *current = wanted;
    }

    /// Cierra y vuelve a abrir la captura de una fuente (recargar una página).
    pub fn restart_capture(&self, kind: &SourceKind) {
        if let Some(key) = CaptureKey::for_source(kind) {
            if let Some(removed) = self.inner.captures.lock().remove(&key) {
                platform::process::spawn_detached("signalframe-close-capture", move || drop(removed));
            }
            self.inner.sync_captures();
        }
    }

    pub fn apply_audio(&self, audio: &AudioSettings) {
        let mixer = &self.inner.mixer;
        mixer.mic.set_volume(audio.mic_volume);
        mixer.mic.set_muted(audio.mic_muted);
        mixer.mic.set_voice_processing(audio.voice_processing);
        mixer.system.set_volume(audio.system_volume);
        mixer.system.set_muted(audio.system_muted);
        mixer.mic.set_filters(&audio.mic_filters);
        mixer.mic.set_talk_only(audio.push_to_talk);
        mixer.system.set_filters(&audio.system_filters);
        mixer.system.set_ducked(true);
        mixer.set_ducking(audio.ducking);
        {
            let mut sounds = mixer.sounds();
            sounds.retain(&audio.sounds);
            for sound in &audio.sounds {
                sounds.set_volume(sound.id, sound.volume);
            }
        }
        let mut sessions = self.inner.audio_sessions.lock();
        // Micrófono
        let want_mic = audio.mic_enabled.then(|| audio.mic_device.clone());
        let have_mic = sessions.mic.as_ref().map(|(device, _)| device.clone());
        if want_mic != have_mic {
            if let Some((_, old)) = sessions.mic.take() {
                platform::process::spawn_detached("signalframe-close-capture", move || drop(old));
            }
            mixer.mic.clear();
            if let Some(device) = want_mic
                && let Some(session) = super::start_mic(device.as_deref(), mixer.mic.clone())
            {
                sessions.mic = Some((device, session));
            }
        }
        // Audio del sistema
        if audio.system_enabled != sessions.system.is_some() {
            if let Some(old) = sessions.system.take() {
                platform::process::spawn_detached("signalframe-close-capture", move || drop(old));
            }
            mixer.system.clear();
            if audio.system_enabled {
                sessions.system = super::start_system_audio(mixer.system.clone());
            }
        }
        // Aplicaciones sueltas y otros micrófonos
        let closed: Vec<ExtraSession> = sessions
            .extras
            .extract_if(|id, session| !audio.extras.iter().any(|e| e.id == *id && e.kind == session.kind))
            .map(|(_, session)| session)
            .collect();
        if !closed.is_empty() {
            platform::process::spawn_detached("signalframe-close-capture", move || drop(closed));
        }
        for extra in &audio.extras {
            let session = sessions.extras.entry(extra.id).or_insert_with(|| {
                let app = matches!(extra.kind, ExtraAudioKind::App { .. });
                let input = Arc::new(if app { AudioInput::default() } else { AudioInput::microphone() });
                input.set_ducked(app);
                mixer.add_input(&input);
                let _session = match &extra.kind {
                    ExtraAudioKind::App { process } => Some(super::start_app_audio(process, input.clone())),
                    ExtraAudioKind::Device { device } => super::start_mic(Some(device), input.clone()),
                };
                ExtraSession { kind: extra.kind.clone(), input, _session }
            });
            session.input.set_volume(extra.volume);
            session.input.set_muted(extra.muted);
            session.input.set_filters(&extra.filters);
        }
    }

    /// La tecla de pulsar para hablar se ha pulsado o soltado.
    pub fn set_talking(&self, on: bool) {
        self.inner.mixer.mic.set_talking(on);
    }

    /// Pico y si llega señal de cada entrada adicional.
    pub fn extra_levels(&self) -> Vec<(u64, (f32, f32), bool)> {
        let sessions = self.inner.audio_sessions.lock();
        sessions.extras.iter().map(|(id, s)| (*id, s.input.take_peak(), s.input.is_live())).collect()
    }

    /// Pico del micro mientras está silenciado (0 si se oye).
    pub fn take_silent_mic_peak(&self) -> f32 {
        self.inner.mixer.mic.take_silent_peak()
    }

    /// Hace sonar un sonido del soundboard en la mezcla y, si se puede y se
    /// quiere (`heard`), también para quien emite.
    pub fn play_sound(&self, sound: &Sound, heard: bool) {
        let leaks = self.inner.audio_sessions.lock().system.is_some() && platform::playback::leaks_into_system_audio();
        self.inner.mixer.play_sound(sound, heard && !leaks);
    }

    /// Para un sonido, o todos (`None`).
    pub fn stop_sounds(&self, id: Option<u64>) {
        self.inner.mixer.sounds().stop(id);
    }

    pub fn sounds_playing(&self) -> Vec<u64> {
        self.inner.mixer.sounds().playing()
    }

    /// Sonidos cuyo archivo no se ha podido leer desde la última consulta.
    pub fn take_failed_sounds(&self) -> Vec<u64> {
        self.inner.mixer.sounds().take_failed()
    }

    /// Hace que se oiga una entrada por la salida de audio, con sus filtros y
    /// aunque esté silenciada (`None`: ninguna). `false` si no se puede: la
    /// entrada no está en marcha o Windows la metería otra vez en el directo.
    pub fn listen(&self, input: Option<AudioInputId>) -> bool {
        let mixer = &self.inner.mixer;
        let source = {
            let sessions = self.inner.audio_sessions.lock();
            let source = match input {
                Some(AudioInputId::Mic) => sessions.mic.is_some().then(|| mixer.mic.clone()),
                Some(AudioInputId::Extra(id)) => sessions.extras.get(&id).map(|e| e.input.clone()),
                // Lo que suena en el equipo ya se oye.
                Some(AudioInputId::System) | None => None,
            };
            source.filter(|_| !(sessions.system.is_some() && platform::playback::leaks_into_system_audio()))
        };
        mixer.set_monitored(source.as_ref());
        source.is_some()
    }

    /// Reabre el micrófono y las cámaras cuando su dispositivo deja de ser el
    /// adecuado o deja de funcionar (ver `AvCapture::needs_restart`): sigue al
    /// micro elegido cuando se enchufa, vuelve al predeterminado si se
    /// desenchufa y recupera una cámara que se desconecta, se para o se cuelga.
    /// En directo no cambia al nuevo predeterminado del sistema mientras el
    /// abierto funcione. Las consultas a CoreAudio/AVFoundation se hacen fuera
    /// de los cerrojos del motor para no frenar el compositor ni la interfaz.
    pub fn check_audio_devices(&self) {
        use super::devices::AvCapture;
        let follow_default = !(self.is_streaming() || self.is_recording());
        let mixer = &self.inner.mixer;
        let mic_snapshot = self.inner.audio_sessions.lock().mic.clone();
        if let Some((device, session)) = mic_snapshot
            && session.downcast_ref::<AvCapture>().is_some_and(|c| c.needs_restart(follow_default))
        {
            let mut sessions = self.inner.audio_sessions.lock();
            if sessions.mic.as_ref().is_some_and(|(_, cur)| Arc::ptr_eq(cur, &session)) {
                log::info!("Reabriendo el micrófono ({})", device.as_deref().unwrap_or("predeterminado del sistema"));
                let old = sessions.mic.take();
                mixer.mic.clear();
                if let Some(fresh) = super::start_mic(device.as_deref(), mixer.mic.clone()) {
                    sessions.mic = Some((device, fresh));
                }
                drop(sessions);
                if let Some((_, old)) = old {
                    platform::process::spawn_detached("signalframe-close-capture", move || drop(old));
                }
            }
        }
        let cameras: Vec<(CaptureKey, Arc<dyn Any + Send + Sync>)> = self
            .inner
            .captures
            .lock()
            .iter()
            .filter(|(key, _)| matches!(key, CaptureKey::Camera(_)))
            .map(|(key, entry)| (key.clone(), entry._session.clone()))
            .collect();
        for (key, session) in cameras {
            if session.downcast_ref::<AvCapture>().is_some_and(|c| c.is_camera() && c.needs_restart(follow_default)) {
                log::info!("Reabriendo la cámara ({key:?})");
                self.inner.reopen_capture(&key);
            }
        }
    }

    /// Cómo está la imagen de cada fuente con captura de `scene` que se ve
    /// (para avisar antes de emitir).
    pub fn frame_health(&self, scene: &Scene) -> Vec<(u64, FrameHealth)> {
        let vertical = self.inner.vertical.lock().is_some();
        let captures = self.inner.captures.lock();
        scene
            .sources
            .iter()
            .filter(|s| shown(s, vertical))
            .filter_map(|source| {
                let key = CaptureKey::for_source(&source.kind)?;
                let health = match captures.get(&key).and_then(|entry| entry.slot.get()) {
                    None => FrameHealth::Missing,
                    // Una página puede ser transparente a propósito.
                    Some(_) if matches!(source.kind, SourceKind::Browser(_)) => FrameHealth::Ok,
                    Some(frame) if super::sys::is_black(&frame) => FrameHealth::Black,
                    Some(_) => FrameHealth::Ok,
                };
                Some((source.id, health))
            })
            .collect()
    }

    // ----- preview -----

    pub fn preview_frame(&self, canvas: Canvas) -> Option<PixelBuffer> {
        self.inner.preview.lock()[ix(canvas)].clone()
    }

    pub fn set_preview_size(&self, canvas: Canvas, width: u32, height: u32) {
        let size = (width.clamp(64, 3840), height.clamp(64, 3840));
        let mut current = self.inner.preview_size.lock();
        current[ix(canvas)] = size;
    }

    /// La ventana gana o pierde el foco.
    pub fn set_preview_background(&self, background: bool) {
        self.inner.preview_background.store(background, Ordering::Relaxed);
    }

    /// Con un juego a pantalla completa el preview baja al mínimo; la emisión y la grabación no cambian.
    pub fn set_gaming(&self, gaming: bool) {
        self.inner.gaming.store(gaming, Ordering::Relaxed);
    }

    pub fn is_gaming(&self) -> bool {
        self.inner.gaming.load(Ordering::Relaxed)
    }

    /// La UI lo llama cada vez que dibuja el preview.
    pub fn preview_seen(&self) {
        self.inner.preview_seen_ns.store(super::sys::now_ns(), Ordering::Relaxed);
    }

    /// ¿Se está pintando el preview (ventana visible)?
    pub fn preview_visible(&self) -> bool {
        super::sys::now_ns().saturating_sub(self.inner.preview_seen_ns.load(Ordering::Relaxed)) < PREVIEW_STALE_NS
    }

    /// Dónde está el mensaje del chat en un lienzo (x, y, ancho, alto), si se ve.
    pub fn chat_rect(&self, canvas: Canvas) -> Option<(f32, f32, f32, f32)> {
        self.inner.chat_rects.lock()[ix(canvas)]
    }

    pub fn native_size(&self, source_id: u64) -> Option<(f32, f32)> {
        self.inner.native_sizes.lock().get(&source_id).copied()
    }

    // ----- sesión -----

    /// La sesión de codificación (audio incluido), creándola si hace falta.
    fn ensure_session<'a>(&self, guard: &'a mut Option<Session>, config: &Config) -> Result<&'a mut Session> {
        if guard.is_none() {
            let audio = Arc::new(AudioFanout::default());
            let sink = audio.clone();
            let started = self.inner.mixer.start_encoding(config.output.audio_bitrate_kbps, Box::new(move |pkt| sink.push(pkt)))?;
            *guard = Some(Session { pipelines: [None, None], recording: None, enhanced: None, audio, started });
        }
        Ok(guard.as_mut().expect("sesión creada"))
    }

    /// Codifica el audio también a la frecuencia que pide cada destino (ver
    /// `Platform::audio_rate`). Necesita la sesión ya creada.
    fn ensure_audio_rates(&self, destinations: &[Destination], config: &Config) -> Result<()> {
        for rate in destinations.iter().map(|d| d.platform.audio_rate()).filter(|r| *r != SAMPLE_RATE) {
            let Some(audio) = self.inner.session.lock().as_ref().map(|s| s.audio.clone()) else { return Ok(()) };
            self.inner.mixer.add_rate(rate, config.output.audio_bitrate_kbps, Box::new(move |pkt| audio.push(pkt)))?;
        }
        Ok(())
    }

    /// Codificador y reparto del lienzo `canvas`, creándolos si hace falta.
    fn ensure_pipeline(&self, canvas: Canvas, config: &Config) -> Result<Arc<Hub>> {
        let _init = self.inner.pipeline_init.lock();
        {
            let guard = self.inner.session.lock();
            if let Some(session) = guard.as_ref()
                && let Some(pipeline) = &session.pipelines[ix(canvas)]
            {
                return Ok(pipeline.hub.clone());
            }
        }
        let video = self.inner.video.lock().clone();
        let out = &config.output;
        let mut vertical_changed = false;
        let (width, height) = match canvas {
            Canvas::Main => (video.width, video.height),
            Canvas::Vertical => {
                let size = (config.vertical.width, config.vertical.height);
                vertical_changed = self.inner.set_vertical_size(Some(size));
                size
            }
        };
        if vertical_changed {
            self.inner.sync_captures();
        }
        // Las plataformas verticales no aceptan HEVC: el vertical va siempre en H.264.
        let kind = match canvas {
            Canvas::Vertical if out.encoder.is_hevc() => EncoderKind::H264Hardware,
            _ => out.encoder,
        };
        let video_kbps = config.stream_bitrate(canvas);
        if video_kbps < config.canvas_bitrate(canvas) {
            log::info!("{width}×{height}: {video_kbps} kbps, el máximo que admiten todos sus destinos");
        }
        let encoder_cfg = VideoEncoderConfig {
            width,
            height,
            fps: video.fps,
            bitrate_kbps: video_kbps,
            keyframe_sec: out.keyframe_interval_sec,
            kind,
            profile: out.profile,
            rate_control: out.rate_control,
            real_time: true,
            quality: None,
        };
        let pipeline = Pipeline::open(&encoder_cfg, out.audio_bitrate_kbps, out.dynamic_bitrate)?;
        let hub = pipeline.hub.clone();
        self.install_pipeline(config, pipeline, |session| &mut session.pipelines[ix(canvas)])?;
        Ok(hub)
    }

    /// Pone `pipeline` en su hueco de la sesión (creándola si hace falta), con
    /// el audio, y se lo pasa al compositor.
    fn install_pipeline(
        &self,
        config: &Config,
        pipeline: Pipeline,
        slot: impl FnOnce(&mut Session) -> &mut Option<Pipeline>,
    ) -> Result<()> {
        let mut guard = self.inner.session.lock();
        let session = self.ensure_session(&mut guard, config)?;
        session.audio.add(&pipeline.hub);
        *slot(session) = Some(pipeline);
        self.inner.publish_encoders(Some(session));
        drop(guard);
        // Fuerza recomposición a resolución completa en el siguiente tick.
        self.inner.scene_version.fetch_add(1, Ordering::Release);
        Ok(())
    }

    /// Suelta los lienzos que ya no emiten ni graban (y la sesión si no queda ninguno).
    fn end_idle_pipelines(&self) {
        let mut guard = self.inner.session.lock();
        let Some(session) = guard.as_mut() else { return };
        for slot in session.pipelines.iter_mut().chain(std::iter::once(&mut session.recording)) {
            if slot.as_ref().is_some_and(|p| p.hub.idle())
                && let Some(pipeline) = slot.take()
            {
                session.audio.remove(&pipeline.hub);
            }
        }
        if session.is_empty() {
            self.inner.mixer.stop_encoding();
            *guard = None;
        }
        self.inner.publish_encoders(guard.as_ref());
        self.inner.scene_version.fetch_add(1, Ordering::Release);
    }

    /// Codificador propio de grabación (calidad independiente del directo).
    fn ensure_recording_pipeline(&self, config: &Config) -> Result<(Arc<Hub>, StreamInfo, KeyframeRequester)> {
        let video = self.inner.video.lock().clone();
        let Some(video_kbps) = config.output.record_quality.bitrate_kbps(video.width, video.height, video.fps) else {
            let hub = self.ensure_pipeline(Canvas::Main, config)?;
            let info = self.inner.session.lock().as_ref()
                .and_then(|s| s.pipelines[0].as_ref())
                .map(|p| p.info.stream_info());
            let Some(info) = info else { bail!(tr("No hay sesión de codificación", "No encoding session")) };
            return Ok((hub, info, self.keyframe_requester(Canvas::Main)));
        };
        let _init = self.inner.pipeline_init.lock();
        {
            let guard = self.inner.session.lock();
            if let Some(session) = guard.as_ref()
                && let Some(pipeline) = &session.recording
            {
                return Ok((pipeline.hub.clone(), pipeline.info.stream_info(), requester_for(&pipeline.encoder)));
            }
        }
        let out = &config.output;
        let kind = out.record_codec.encoder_kind();
        let encoder_cfg = VideoEncoderConfig {
            width: video.width,
            height: video.height,
            fps: video.fps,
            bitrate_kbps: video_kbps,
            keyframe_sec: out.keyframe_interval_sec,
            kind,
            profile: H264Profile::High,
            rate_control: RateControl::Abr,
            real_time: false,
            quality: out.record_quality.vt_quality(),
        };
        let pipeline = Pipeline::open(&encoder_cfg, out.audio_bitrate_kbps, false)?;
        let opened = (pipeline.hub.clone(), pipeline.info.stream_info(), requester_for(&pipeline.encoder));
        self.install_pipeline(config, pipeline, |session| &mut session.recording)?;
        Ok(opened)
    }

    fn keyframe_requester(&self, canvas: Canvas) -> KeyframeRequester {
        let encoder = self.inner.session.lock().as_ref()
            .and_then(|s| s.pipelines[ix(canvas)].as_ref())
            .map(|p| Arc::downgrade(&p.encoder));
        Arc::new(move |_, need| {
            if let Some(encoder) = encoder.as_ref().and_then(Weak::upgrade) {
                encoder.request(need);
            }
        })
    }

    fn hub(&self, canvas: Canvas) -> Option<Arc<Hub>> {
        self.inner.session.lock().as_ref().and_then(|s| s.pipelines[ix(canvas)].as_ref()).map(|p| p.hub.clone())
    }

    pub fn is_streaming(&self) -> bool {
        self.inner.stream_started.lock().is_some()
    }

    pub fn is_recording(&self) -> bool {
        self.inner.record_started.lock().is_some()
    }

    pub fn start_stream(&self, config: &Config) -> Result<()> {
        if !self.inner.running.load(Ordering::Relaxed) {
            bail!(tr("SignalFrame se está cerrando", "SignalFrame is closing"));
        }
        if self.is_streaming() {
            return Ok(());
        }
        let destinations: Vec<_> =
            config.destinations.iter().filter(|d| d.enabled && d.is_configured()).map(Destination::for_stream).collect();
        if destinations.is_empty() {
            bail!(tr(
                "No hay destinos activos con servidor y clave. Configúralos en Ajustes → Emisión.",
                "No active destinations with a server and stream key. Set them up in Settings → Stream.",
            ));
        }
        // Twitch con Enhanced Broadcasting va por su cuenta (su servidor lo da Twitch).
        let (enhanced, destinations): (Vec<_>, Vec<_>) =
            destinations.into_iter().partition(|d| d.uses_enhanced(config));
        for dest in &destinations {
            super::rtmp::parse_url(&dest.server).map_err(|e| anyhow::anyhow!("{}: {e}", dest.name))?;
        }
        let groups: Vec<(Canvas, Vec<_>)> = Canvas::ALL
            .into_iter()
            .map(|canvas| (canvas, destinations.iter().filter(|d| config.dest_canvas(d) == canvas).cloned().collect::<Vec<_>>()))
            .filter(|(_, dests)| !dests.is_empty())
            .collect();
        let mut hubs = Vec::with_capacity(groups.len());
        for (canvas, _) in &groups {
            match self.ensure_pipeline(*canvas, config) {
                Ok(hub) => hubs.push(hub),
                Err(e) => {
                    self.end_idle_pipelines();
                    return Err(e);
                }
            }
        }
        if let Err(e) = self.ensure_audio_rates(&destinations, config) {
            self.end_idle_pipelines();
            return Err(e);
        }
        for ((canvas, dests), hub) in groups.iter().zip(hubs) {
            let headers = hub.headers.lock().clone();
            let broadcaster = Broadcaster::start(
                self.inner.output_workers.clone(),
                dests,
                self.broadcast_options(*canvas, config),
                headers,
                self.keyframe_requester(*canvas),
            );
            *hub.broadcaster.write() = Some(broadcaster);
            hub.sync_headers();
        }
        *self.inner.stream_started.lock() = Some(Instant::now());
        self.inner.sync_captures();
        let names: Vec<&str> = destinations.iter().chain(&enhanced).map(|d| d.name.as_str()).collect();
        let video = self.inner.video.lock().clone();
        log::info!(
            "Emisión iniciada: {} · {}×{}@{} · {} {} kbps · audio {} kbps",
            names.join(", "), video.width, video.height, video.fps,
            config.output.encoder.label(), config.output.video_bitrate_kbps, config.output.audio_bitrate_kbps,
        );
        if let Some(dest) = enhanced.first() {
            self.start_enhanced(dest, config);
        }
        Ok(())
    }

    fn broadcast_options(&self, canvas: Canvas, config: &Config) -> BroadcastOptions {
        let hevc = self
            .inner
            .session
            .lock()
            .as_ref()
            .and_then(|s| s.pipelines[ix(canvas)].as_ref())
            .is_some_and(|p| p.info.hevc);
        BroadcastOptions {
            hevc,
            auto_reconnect: config.output.auto_reconnect,
            // Un directo no se da por perdido: si la red o el servidor vuelven
            // dentro de una hora, el destino vuelve como mucho 10 s después.
            max_reconnect_attempts: None,
            video_tracks: 1,
        }
    }

    /// Suma un destino a la emisión en curso. Si es el primero de su lienzo,
    /// arranca el codificador de ese lienzo.
    pub fn add_destination(&self, dest: &Destination, config: &Config) -> Result<()> {
        if !self.is_streaming() {
            return Ok(());
        }
        if !dest.is_configured() {
            bail!("{}", trf!("{}: falta el servidor o la clave", "{}: missing server or stream key", dest.name));
        }
        let dest = &dest.for_stream();
        if dest.uses_enhanced(config) {
            self.start_enhanced(dest, config);
            return Ok(());
        }
        self.add_regular_destination(dest, config)
    }

    /// Como [`Self::add_destination`], sin Enhanced Broadcasting.
    fn add_regular_destination(&self, dest: &Destination, config: &Config) -> Result<()> {
        if !self.is_streaming() {
            return Ok(());
        }
        super::rtmp::parse_url(&dest.server).map_err(|e| anyhow::anyhow!("{}: {e}", dest.name))?;
        let canvas = config.dest_canvas(dest);
        let hub = self.ensure_pipeline(canvas, config)?;
        if let Err(e) = self.ensure_audio_rates(std::slice::from_ref(dest), config) {
            self.end_idle_pipelines();
            return Err(e);
        }
        self.limit_bitrate(canvas, dest.platform.max_bitrate_kbps());
        let options = self.broadcast_options(canvas, config);
        let requester = self.keyframe_requester(canvas);
        let mut broadcaster = hub.broadcaster.write();
        match broadcaster.as_mut() {
            Some(b) => b.add(dest),
            None => {
                let headers = hub.headers.lock().clone();
                *broadcaster = Some(Broadcaster::start(
                    self.inner.output_workers.clone(), std::slice::from_ref(dest), options, headers, requester,
                ));
            }
        }
        Ok(())
    }

    /// Baja el bitrate de un lienzo que ya emite si supera `max` (el de un
    /// destino que se suma en pleno directo).
    fn limit_bitrate(&self, canvas: Canvas, max: u32) {
        let guard = self.inner.session.lock();
        let Some(pipeline) = guard.as_ref().and_then(|s| s.pipelines[ix(canvas)].as_ref()) else { return };
        if let Some(governor) = &pipeline.governor {
            governor.lock().limit(max);
        }
        let current = pipeline.encoder.bitrate_kbps();
        if current > max && pipeline.encoder.set_bitrate(max) {
            log::info!("Bitrate limitado por un destino nuevo: {current} → {max} kbps");
        }
    }

    /// Quita un destino de la emisión en curso. Si su lienzo se queda sin
    /// destinos (y no se graba), se para su codificador.
    pub fn remove_destination(&self, id: u64) {
        if self.remove_enhanced(id) {
            self.end_idle_pipelines();
            return;
        }
        let mut emptied = false;
        for canvas in Canvas::ALL {
            let Some(hub) = self.hub(canvas) else { continue };
            let mut slot = hub.broadcaster.write();
            if let Some(b) = slot.as_mut()
                && b.remove(id)
                && b.is_empty()
            {
                slot.take();
                emptied = true;
            }
        }
        if emptied {
            self.end_idle_pipelines();
        }
    }

    /// Recupera un punto común de audio y vídeo en las publicaciones conectadas.
    pub fn resync_stream(&self) -> bool {
        let guard = self.inner.session.lock();
        let Some(session) = guard.as_ref() else { return false };
        let now = Instant::now();
        let cutoff = now.saturating_duration_since(session.started).as_millis() as u32;
        let hubs = session.pipelines.iter().flatten().map(|p| &p.hub)
            .chain(session.enhanced.iter().map(|e| &e.hub));
        let mut requested = false;
        for hub in hubs {
            if let Some(b) = hub.broadcaster.read().as_ref() {
                requested |= b.resync(cutoff);
            }
        }
        if requested { self.inner.mixer.resync(now); }
        requested
    }

    pub fn stop_stream(&self) {
        let _install = self.inner.enhanced.installing.lock();
        self.inner.enhanced.reset();
        if let Some(session) = self.inner.session.lock().as_mut() {
            session.stop_enhanced();
        }
        for canvas in Canvas::ALL {
            if let Some(hub) = self.hub(canvas)
                && let Some(b) = hub.broadcaster.write().take()
            {
                b.stop();
            }
        }
        if let Some(started) = self.inner.stream_started.lock().take() {
            log::info!("Emisión detenida tras {} s", started.elapsed().as_secs());
        }
        self.end_idle_pipelines();
        self.inner.sync_captures();
    }

    /// Graba el lienzo principal.
    pub fn start_record(&self, config: &Config) -> Result<PathBuf> {
        if !self.inner.running.load(Ordering::Relaxed) {
            bail!(tr("SignalFrame se está cerrando", "SignalFrame is closing"));
        }
        if let Some(path) = self.inner.last_record_path.lock().clone().filter(|_| self.is_recording()) {
            return Ok(path);
        }
        let (hub, info, requester) = self.ensure_recording_pipeline(config)?;
        let headers = hub.headers.lock().clone();
        let result = Recorder::start(
            &config.output.record_dir, info, headers, requester.clone(), &self.inner.output_workers,
        );
        match result {
            Ok(recorder) => {
                let path = recorder.path.clone();
                *self.inner.last_record_error.lock() = recorder.error.clone();
                *hub.recorder.write() = Some(recorder);
                hub.sync_headers();
                requester(None, KeyframeNeed::Now);
                *self.inner.record_started.lock() = Some(RecordClock::start());
                *self.inner.last_record_path.lock() = Some(path.clone());
                self.inner.sync_captures();
                Ok(path)
            }
            Err(e) => {
                self.end_idle_pipelines();
                Err(e)
            }
        }
    }

    /// Pausa o reanuda la grabación, que sigue en el mismo archivo. El directo
    /// no lo nota. `false` si no se está grabando.
    pub fn set_record_paused(&self, paused: bool) -> bool {
        let hubs = self.all_hubs();
        let mut clock = self.inner.record_started.lock();
        let Some(clock) = clock.as_mut() else { return false };
        clock.set_paused(paused);
        for hub in hubs {
            if let Some(recorder) = hub.recorder.read().as_ref() {
                // Un keyframe forzado lo pagarían en calidad los espectadores:
                // si se comparte codificador con el directo, vale el siguiente.
                let live = hub.broadcaster.read().is_some();
                recorder.set_paused(paused, if live { KeyframeNeed::Recovery } else { KeyframeNeed::Now });
            }
        }
        true
    }

    pub fn stop_record(&self) -> Option<PathBuf> {
        let mut path = None;
        let hubs: Vec<Arc<Hub>> = {
            let guard = self.inner.session.lock();
            guard.as_ref().map(|s| {
                s.recording.iter().chain(s.pipelines[0].iter()).map(|p| p.hub.clone()).collect()
            }).unwrap_or_default()
        };
        for hub in hubs {
            if let Some(r) = hub.recorder.write().take() {
                // Al cerrarse el canal, el grabador drena la cola y finaliza el archivo.
                path = Some(r.path);
            }
        }
        *self.inner.record_started.lock() = None;
        self.end_idle_pipelines();
        self.inner.sync_captures();
        path
    }

    /// Empieza a guardar en memoria los últimos `config.replay.seconds`.
    /// Comparte el codificador del directo o el de la grabación si ya hay uno.
    pub fn start_replay(&self, config: &Config) -> Result<()> {
        if !self.inner.running.load(Ordering::Relaxed) {
            bail!(tr("SignalFrame se está cerrando", "SignalFrame is closing"));
        }
        if self.is_replaying() {
            return Ok(());
        }
        let running = {
            let guard = self.inner.session.lock();
            let pipeline = guard.as_ref().and_then(|s| s.pipelines[0].as_ref().or(s.recording.as_ref()));
            pipeline.map(|p| (p.hub.clone(), p.info.stream_info()))
        };
        let (hub, info) = match running {
            Some(running) => running,
            None => {
                let hub = self.ensure_pipeline(Canvas::Main, config)?;
                let info = self.inner.session.lock().as_ref()
                    .and_then(|s| s.pipelines[0].as_ref())
                    .map(|p| p.info.stream_info());
                let Some(info) = info else { bail!(tr("No hay sesión de codificación", "No encoding session")) };
                (hub, info)
            }
        };
        *hub.replay.write() = Some(ReplayBuffer::new(info, config.replay.seconds));
        self.inner.sync_captures();
        Ok(())
    }

    pub fn stop_replay(&self) {
        for hub in self.all_hubs() {
            *hub.replay.write() = None;
        }
        self.end_idle_pipelines();
        self.inner.sync_captures();
    }

    /// Cambia la duración de la repetición en marcha, sin perder lo guardado.
    pub fn set_replay_seconds(&self, seconds: u32) {
        for hub in self.all_hubs() {
            if let Some(replay) = hub.replay.read().as_ref() {
                replay.set_seconds(seconds);
            }
        }
    }

    pub fn is_replaying(&self) -> bool {
        self.replay_seconds().is_some()
    }

    /// Segundos que se podrían guardar ahora (`None`: parada).
    pub fn replay_seconds(&self) -> Option<u32> {
        self.all_hubs().iter().find_map(|hub| hub.replay.read().as_ref().map(ReplayBuffer::seconds))
    }

    /// Escribe la repetición en la carpeta de grabaciones. Bloquea mientras escribe.
    pub fn save_replay(&self, dir: &str) -> Result<PathBuf> {
        for hub in self.all_hubs() {
            let clip = hub.replay.read().as_ref().map(|replay| (replay.info.clone(), replay.snapshot()));
            if let Some((info, packets)) = clip {
                if !packets.iter().any(|p| p.keyframe && !p.header) {
                    bail!(tr("La repetición aún no tiene nada que guardar", "The replay has nothing to save yet"));
                }
                let headers = hub.headers.lock().clone();
                return super::recorder::write_clip(dir, &info, &headers, &packets);
            }
        }
        bail!(tr("La repetición instantánea no está activada", "Instant replay is not running"))
    }

    fn all_hubs(&self) -> Vec<Arc<Hub>> {
        let guard = self.inner.session.lock();
        guard.as_ref().map(|s| s.pipelines.iter().chain([&s.recording]).flatten().map(|p| p.hub.clone()).collect()).unwrap_or_default()
    }

    /// Picos de audio desde la última lectura (para los vúmetros).
    pub fn levels(&self) -> Levels {
        let mixer = &self.inner.mixer;
        Levels {
            mic: mixer.mic.take_peak(),
            system: mixer.system.take_peak(),
            master: mixer.take_master_peak(),
            mic_live: mixer.mic.is_live(),
            system_live: mixer.system.is_live(),
            mic_clipping: mixer.mic.clipping(),
        }
    }

    pub fn stats(&self) -> Stats {
        let inner = &self.inner;
        // Cada lock en su propia sentencia: los temporales de un literal de struct
        // viven hasta el final de la expresión y se bloquearían entre sí.
        let stream_started = *inner.stream_started.lock();
        let record_started = *inner.record_started.lock();
        let mut stats = Stats {
            render_fps: inner.render_fps_x100.load(Ordering::Relaxed) as f32 / 100.0,
            frames_lagged: inner.frames_lagged.load(Ordering::Relaxed),
            stream_secs: stream_started.map(|t| t.elapsed().as_secs()).unwrap_or(0),
            record_secs: record_started.map(|t| t.elapsed().as_secs()).unwrap_or(0),
            record_paused: record_started.is_some_and(|t| t.paused_at.is_some()),
            streaming: stream_started.is_some(),
            recording: record_started.is_some(),
            ..Stats::default()
        };
        let session = inner.session.lock();
        self.enhanced_stats(session.as_ref(), &mut stats);
        if let Some(session) = session.as_ref() {
            for (canvas, pipeline) in Canvas::ALL.into_iter().zip(&session.pipelines) {
                let Some(pipeline) = pipeline else { continue };
                stats.frames_encoded += pipeline.encoder.frames_encoded();
                stats.add_encoder(canvas, pipeline.kind, &pipeline.encoder, None);
                stats.bitrates.push(CanvasBitrate {
                    canvas,
                    current: pipeline.encoder.bitrate_kbps(),
                    target: pipeline.info.video_kbps,
                });
                if let Some(b) = pipeline.hub.broadcaster.read().as_ref() {
                    stats.add_destinations(b);
                }
                if let Some(r) = pipeline.hub.recorder.read().as_ref() {
                    stats.record_bytes = r.bytes.load(Ordering::Relaxed);
                }
            }
            if let Some(recording) = &session.recording {
                if session.pipelines[0].is_none() {
                    stats.frames_encoded += recording.encoder.frames_encoded();
                }
                stats.add_encoder(Canvas::Main, recording.kind, &recording.encoder, Some(tr("Grabación", "Recording").into()));
                if let Some(r) = recording.hub.recorder.read().as_ref() {
                    stats.record_bytes = r.bytes.load(Ordering::Relaxed);
                }
            }
        }
        drop(session);
        stats.record_error = inner.last_record_error.lock().lock().clone();
        let (cpu, mem) = inner.cpu.lock().sample();
        stats.cpu_percent = cpu;
        stats.mem_mb = mem;
        let renderer = inner.renderer.lock().clone();
        stats.gpu = inner.gpu.lock().sample(&renderer);
        stats
    }

    pub fn wait_for_outputs(&self) {
        self.inner.output_workers.wait();
    }

    pub fn shutdown(&self) {
        self.stop_stream();
        self.stop_record();
        self.inner.running.store(false, Ordering::Relaxed);
        self.inner.mixer.shutdown();
        self.inner.captures.lock().clear();
        *self.inner.capture_slots.lock() = Arc::default();
        *self.inner.audio_sessions.lock() = AudioSessions::default();
    }
}

// =====================================================================
// Bitrate dinámico
// =====================================================================

const ADAPT_INTERVAL: Duration = Duration::from_millis(250);

struct Governor {
    target: u32,
    minimum: u32,
    last_sample: Option<Instant>,
    last_change: Option<Instant>,
    calm_since: Option<Instant>,
    previous: HashMap<u64, QueueSample>,
}

impl Governor {
    fn new(target: u32, tracks: usize) -> Self {
        let minimum = (tracks as u32 * 100).max(300).min(target);
        Self { target, minimum, last_sample: None, last_change: None, calm_since: None, previous: HashMap::new() }
    }

    /// No volver a subir por encima de `max`.
    fn limit(&mut self, max: u32) {
        self.target = self.target.min(max);
        self.minimum = self.minimum.min(self.target);
    }

    /// Con varios destinos manda el más sano: si la subida no da abasto se
    /// saturan todos y se baja; si sólo uno va lento (su servidor, su ruta),
    /// él descarta frames sin rebajar la calidad de los demás.
    fn step(&mut self, samples: &[QueueSample], current: u32, now: Instant) -> Option<u32> {
        let interval = self.last_sample.replace(now).map(|t| now.saturating_duration_since(t));
        let since_change = self.last_change.map_or(Duration::MAX, |t| now.saturating_duration_since(t));
        let mut next: Option<u32> = None;
        let mut calm = false;
        self.previous.retain(|id, _| samples.iter().any(|s| s.id == *id));
        for &sample in samples {
            let previous = self.previous.insert(sample.id, sample);
            let full = previous.map_or(sample.overflows > 0, |p| sample.overflows > p.overflows);
            calm |= !full && sample.fill <= 0.05;
            let draining = previous.is_some_and(|p| sample.fill + 0.02 < p.fill);
            let sustained = sample.fill >= 0.16 && previous.is_some_and(|p| p.fill >= 0.10);
            let throughput = previous.zip(interval).filter(|(_, dt)| !dt.is_zero()).map(|(p, dt)| {
                let bytes = sample.video_bytes.saturating_sub(p.video_bytes);
                (bytes as f64 * 8.0 * 0.90 / (1000.0 * dt.as_secs_f64())) as u32
            });
            let surge = previous.is_some_and(|p| sample.fill - p.fill > 0.10)
                && throughput.is_some_and(|kbps| kbps < current / 3);
            let urgent = full || surge || sample.fill >= 0.55;
            let proposal = 'proposal: {
                if !full && (draining || !(sustained || urgent)) {
                    break 'proposal current;
                }
                let cooldown = if urgent { Duration::from_millis(500) } else { Duration::from_secs(1) };
                if since_change < cooldown {
                    break 'proposal current;
                }
                // Sólo una cola con trabajo pendiente permite estimar la capacidad de subida.
                let measured = throughput.filter(|_| surge || previous.is_some_and(|p| p.fill >= 0.10));
                // Tras una bajada pueden quedar fotogramas grandes en la cola. Si ya sale
                // vídeo al ritmo necesario, deja que se vacíe antes de recortar más calidad.
                if !full && measured.is_some_and(|kbps| kbps >= current * 95 / 100) {
                    break 'proposal current;
                }
                let ceiling = current * 3 / 4;
                let (bitrate, floor) = match measured {
                    Some(0) => (current / 2, self.target / 4),
                    Some(kbps) => (kbps, self.minimum),
                    None => (ceiling, self.target / 4),
                };
                bitrate.min(if full { ceiling } else { current }).max(floor).max(self.minimum).min(current)
            };
            next = Some(next.map_or(proposal, |n| n.max(proposal)));
        }
        let mut next = next.unwrap_or(current);
        if !calm {
            self.calm_since = None;
        } else {
            let since = *self.calm_since.get_or_insert(now);
            if current < self.target && now.saturating_duration_since(since) >= Duration::from_secs(10)
                && since_change >= Duration::from_secs(5) {
                next = (current + (self.target / 10).max(100)).min(self.target);
            }
        }
        if next == current {
            return None;
        }
        self.last_change = Some(now);
        Some(next)
    }
}

fn adapt_bitrate(inner: &Inner, now: Instant) {
    let Some(session) = inner.session.try_lock() else { return };
    let Some(session) = session.as_ref() else { return };
    enhanced_session::adapt_enhanced(session, now);
    for pipeline in session.pipelines.iter().flatten() {
        let Some(governor) = &pipeline.governor else { continue };
        let broadcaster = pipeline.hub.broadcaster.read();
        let Some(broadcaster) = broadcaster.as_ref() else { continue };
        let samples = broadcaster.queue_samples();
        let current = pipeline.encoder.bitrate_kbps();
        if let Some(kbps) = governor.lock().step(&samples, current, now)
            && pipeline.encoder.set_bitrate(kbps)
        {
            log::info!("Bitrate dinámico: {current} → {kbps} kbps ({}×{})", pipeline.info.width, pipeline.info.height);
        }
    }
}

// =====================================================================
// Hilo de composición
// =====================================================================

const PREVIEW_STALE_NS: u64 = 1_500_000_000;
const PREVIEW_POKE_NS: u64 = 700_000_000;

/// Suavizado de las transiciones (entra y sale despacio).
pub(super) fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

struct RenderInput {
    slot: CaptureSlot,
    generation: (u64, u64),
    size_only: bool,
    last_size: Option<(usize, usize)>,
}

impl Drop for RenderInput {
    fn drop(&mut self) {
        if !self.size_only {
            self.slot.raw.video_users.fetch_sub(1, Ordering::Relaxed);
        }
        if let Some(mask) = &self.slot.mask {
            mask.release();
        }
    }
}

impl RenderInput {
    fn changed(&mut self) -> bool {
        let generation = self.slot.generation();
        if std::mem::replace(&mut self.generation, generation) == generation {
            return false;
        }
        if !self.size_only {
            return true;
        }
        // Aunque no aporte píxeles, el editor necesita el tamaño nativo para el recorte.
        let size = self.slot.frame().map(|s| (s.frame.width(), s.frame.height()));
        std::mem::replace(&mut self.last_size, size) != size
    }
}

/// Entradas resueltas para una escena y un lienzo. Sólo las fuentes que se ven
/// invalidan el frame. Una fuente con máscara sigue la generación del par
/// (imagen, máscara) en cuanto Vision entrega su primer resultado.
struct RenderScene {
    original: Arc<Scene>,
    layout: Arc<Scene>,
    size: (u32, u32),
    frames: HashMap<usize, RenderInput>,
    /// Final (ms UNIX) y segundos visibles en la última comprobación.
    clocks: Vec<(u64, u64)>,
}

impl RenderScene {
    fn resolve(original: &Arc<Scene>, canvas: Canvas, size: (u32, u32), slots: &CaptureSlots) -> Self {
        let layout = match canvas {
            Canvas::Main => original.clone(),
            Canvas::Vertical => Arc::new(original.for_canvas(canvas)),
        };
        let (w, h) = (size.0 as f32, size.1 as f32);
        let background = layout.sources.iter().rposition(|s| {
            s.visible && matches!(s.kind, SourceKind::Color { .. }) && s.opacity >= 1.0
                && s.x <= 0.0 && s.y <= 0.0 && s.x + s.w >= w && s.y + s.h >= h
        });
        let mut frames = HashMap::new();
        let mut clocks = Vec::new();
        for (i, source) in layout.sources.iter().enumerate() {
            if !source.visible || source.w < 1.0 || source.h < 1.0 || source.opacity <= 0.001 {
                continue;
            }
            if let Some(key) = CaptureKey::for_source(&source.kind)
                && let Some(mut slot) = slots.get(&key).cloned()
            {
                let outside = source.x >= w || source.y >= h || source.x + source.w <= 0.0 || source.y + source.h <= 0.0;
                let size_only = background.is_some_and(|bg| i < bg) || (outside && !source.effects.shadow);
                if !size_only {
                    slot.raw.video_users.fetch_add(1, Ordering::Relaxed);
                }
                if size_only || !source.effects.remove_background {
                    slot.mask = None;
                } else if let Some(mask) = &slot.mask {
                    mask.acquire();
                }
                frames.insert(i, RenderInput { slot, generation: (0, 0), size_only, last_size: None });
            }
            if let SourceKind::Countdown(c) = &source.kind
                && let CountdownState::Running { ends_at_ms } = c.state
            {
                clocks.push((ends_at_ms, u64::MAX));
            }
        }
        Self { original: original.clone(), layout, size, frames, clocks }
    }

    fn changed(&mut self, now_ms: u64) -> bool {
        let mut changed = false;
        for input in self.frames.values_mut() {
            changed |= input.changed();
        }
        if !self.clocks.is_empty() {
            for (end, previous) in &mut self.clocks {
                let seconds = end.saturating_sub(now_ms).div_ceil(1000);
                changed |= std::mem::replace(previous, seconds) != seconds;
            }
        }
        changed
    }

    fn layers(&self, comp: &mut Compositor, now_ms: u64) -> Vec<super::compositor::Layer> {
        comp.compose_at(&self.layout, now_ms, |i| self.frames.get(&i)?.slot.frame())
    }
}

/// Encola todos los pases del lienzo en Direct3D (`commit`) sin bloquear la CPU aún.
fn submit_scene(
    comp: &mut Compositor,
    scene: &RenderScene,
    from: Option<(&RenderScene, f32, TransitionKind)>,
    now_ms: u64,
    target: Target,
    preview_size: Option<(u32, u32)>,
    twitch_only: bool,
) -> Option<(super::compositor::PendingRender, Option<Vec<super::compositor::Layer>>)> {
    // Las de un `compose` anterior ya no valen.
    comp.take_twitch_layers();
    let Some((from, t, kind)) = from else {
        let mut layers = scene.layers(comp, now_ms);
        on_top_in_preview(comp, target, &mut layers);
        if twitch_only {
            comp.append_live_alert(&mut layers);
        }
        let pending = comp
            .submit_frame(&layers, target, preview_size)
            .or_else(|| preview_size.and_then(|_| comp.submit_frame(&layers, target, None)))?;
        return Some((pending, Some(layers)));
    };
    let (mut first, mut second, opacity) = match kind {
        TransitionKind::FadeToBlack => {
            let (shown, opacity) = if t < 0.5 { (from, 1.0 - ease(t * 2.0)) } else { (scene, ease(t * 2.0 - 1.0)) };
            (shown.layers(comp, now_ms), None, opacity)
        }
        TransitionKind::Slide => {
            // Las dos escenas en una sola pasada: más barato que un fundido.
            let width = scene.size.0 as f32;
            let t = ease(t);
            let mut layers = from.layers(comp, now_ms);
            comp.take_twitch_layers();
            layers.iter_mut().for_each(|layer| layer.shift(-width * t));
            let mut incoming = scene.layers(comp, now_ms);
            incoming.iter_mut().for_each(|layer| layer.shift(width * (1.0 - t)));
            layers.append(&mut incoming);
            on_top_in_preview(comp, target, &mut layers);
            let pending = comp
                .submit_frame(&layers, target, preview_size)
                .or_else(|| preview_size.and_then(|_| comp.submit_frame(&layers, target, None)))?;
            return Some((pending, Some(layers)));
        }
        TransitionKind::Fade | TransitionKind::Cut => {
            (from.layers(comp, now_ms), Some(scene.layers(comp, now_ms)), ease(t))
        }
    };
    on_top_in_preview(comp, target, second.as_mut().unwrap_or(&mut first));
    let mut submit = |preview| comp.submit_transition(&first, second.as_deref(), opacity, target, preview);
    let pending = submit(preview_size).or_else(|| preview_size.and_then(|_| submit(None)))?;
    Some((pending, None))
}

/// En el preview sin emisión, lo que sólo va a Twitch se pinta encima de todo,
/// como en la copia para Twitch. En la salida de programa se queda en `comp`.
fn on_top_in_preview(comp: &mut Compositor, target: Target, layers: &mut Vec<super::compositor::Layer>) {
    if matches!(target, Target::Preview(..))
        && let Some(twitch) = comp.take_twitch_layers()
    {
        layers.extend(twitch.layers);
    }
}

/// La salida que se ve en el preview: la que lleva lo de Twitch, si la hay.
fn shown_output<'a>(twitch: &'a Option<(PixelBuffer, bool)>, out: &'a Option<PixelBuffer>) -> Option<&'a PixelBuffer> {
    twitch.as_ref().map(|(frame, _)| frame).or(out.as_ref())
}

/// Peticiones de keyframe a un codificador de una sola pista (sin retenerlo).
fn requester_for(encoder: &Arc<VideoEncoder>) -> KeyframeRequester {
    let weak = Arc::downgrade(encoder);
    Arc::new(move |_, need| {
        if let Some(encoder) = weak.upgrade() {
            encoder.request(need);
        }
    })
}

/// Reparte 30 actualizaciones en la rejilla del programa, también a 50 Hz.
/// ¿Toca dibujar el preview en este fotograma? Reparte `limit` por segundo.
/// Fps del preview en modo ahorro: con la ventana en uso y en segundo plano.
const ECO_FPS: u32 = 30;
const BACKGROUND_FPS: u32 = 15;
const GAMING_FPS: u32 = 5;

fn preview_tick(index: u64, fps: u32, limit: u32) -> bool {
    let (fps, limit) = (u64::from(fps), u64::from(limit));
    fps <= limit || (index % fps) * limit % fps < limit
}

fn lcm(a: u64, b: u64) -> u64 {
    fn gcd(a: u64, b: u64) -> u64 { if b == 0 { a } else { gcd(b, a % b) } }
    (a / gcd(a, b).max(1)).saturating_mul(b)
}

fn time_stage<T>(enabled: bool, elapsed: &mut Duration, work: impl FnOnce() -> T) -> T {
    let Some(start) = enabled.then(Instant::now) else { return work() };
    let result = work();
    *elapsed += start.elapsed();
    result
}

/// Indica a Windows que la sesión tiene plazos de audio/vídeo también cuando
/// la ventana pasa al fondo. Impide la suspensión por inactividad mientras haya
/// codificación; la pantalla puede apagarse y la petición se libera al parar.
/// Con una pantalla o ventana capturada en directo, impide también que se
/// apague la pantalla: apagada, la captura se queda en negro o congelada (y
/// muchos monitores externos se desconectan y paran la captura).
struct LiveActivity {
    _activity: platform::process::Activity,
    keeps_display: bool,
}

impl LiveActivity {
    fn start(keep_display: bool) -> Self {
        let activity = platform::process::Activity::begin(keep_display, "Grabación o transmisión en curso");
        Self { _activity: activity, keeps_display: keep_display }
    }
}

/// Uso de CPU (porcentaje de un núcleo) y memoria física del proceso.
#[derive(Default)]
struct CpuSampler {
    last: Option<(Instant, f64)>,
    cpu: f32,
    mem: f32,
}

impl CpuSampler {
    fn sample(&mut self) -> (f32, f32) {
        let now = Instant::now();
        if self.last.is_some_and(|(t, _)| now.saturating_duration_since(t) < Duration::from_millis(900)) {
            return (self.cpu, self.mem);
        }
        let total = platform::process::cpu_time_secs();
        if let Some((t, prev)) = self.last {
            let dt = now.saturating_duration_since(t).as_secs_f64();
            if dt > 0.0 {
                self.cpu = (((total - prev).max(0.0) / dt) * 100.0) as f32;
            }
        }
        self.last = Some((now, total));
        if let Some(footprint) = platform::process::phys_footprint() {
            self.mem = footprint as f32 / (1024.0 * 1024.0);
        }
        (self.cpu, self.mem)
    }
}

#[cfg(test)]
mod tests;
