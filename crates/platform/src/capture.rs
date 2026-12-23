//! Captura: pantallas y ventanas (Windows.Graphics.Capture), audio del sistema
//! (WASAPI en bucle), micrófonos (WASAPI) y cámaras (Media Foundation).
//!
//! La API es la de la versión de macOS (ScreenCaptureKit + AVFoundation): las
//! muestras llegan a un `SampleHandler` como `SampleBuffer`.

use crate::media::{HostClock, SampleBuffer, MediaTime};
use std::sync::Arc;

/// Recibe las muestras de una captura (en un hilo de la captura).
pub trait SampleHandler: Send + Sync + 'static {
    fn video(&self, sample: &SampleBuffer, clock: Option<&HostClock>);
    fn audio(&self, sample: &SampleBuffer, clock: Option<&HostClock>);
}

// ---------- Sonido de una aplicación ----------

/// Captura lo que suena en una aplicación (y en sus procesos hijos), sin el
/// resto del sistema. Se detiene al soltarla.
pub struct AppAudio {
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl AppAudio {
    /// `process`: nombre del ejecutable sin extensión. Si no está abierto se
    /// espera a que lo esté, y si se cierra se vuelve a buscar.
    pub fn start(process: &str, rate: u32, handler: Arc<dyn SampleHandler>) -> Self {
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        crate::capture_win::spawn_app_audio(process.to_owned(), rate, handler, stop.clone());
        Self { stop }
    }
}

impl Drop for AppAudio {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
    }
}

/// Aplicación que está en primer plano.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreground {
    /// Nombre del proceso, sin extensión.
    pub app: String,
    /// Es la propia SignalFrame.
    pub own: bool,
    /// Ocupa su pantalla entera (un juego, un vídeo a pantalla completa).
    pub fullscreen: bool,
}

pub fn foreground() -> Option<Foreground> {
    crate::capture_win::foreground()
}

// ---------- Pantallas y ventanas ----------

/// Pantalla capturable.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: u32,
    pub width: u32,
    pub height: u32,
}

/// Ventana capturable, con lo necesario para filtrarla.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: u32,
    pub title: String,
    /// Nombre y PID de la aplicación (si se conoce).
    pub app: Option<(String, i32)>,
    pub layer: isize,
    pub width: f64,
    pub height: f64,
}

/// Contenido capturable.
pub struct Shareable {
    displays: Vec<Display>,
    windows: Vec<Window>,
}

impl Shareable {
    pub fn displays(&self) -> Vec<Display> {
        self.displays.clone()
    }

    pub fn windows(&self) -> Vec<Window> {
        self.windows.clone()
    }

    fn now() -> Self {
        let displays =
            crate::draw::displays().into_iter().map(|d| Display { id: d.id, width: d.width, height: d.height }).collect();
        Self { displays, windows: crate::capture_win::windows() }
    }
}

/// Pide el contenido capturable; `then` se llama una vez (en otro hilo) con el
/// resultado, o `None` si falla.
pub fn fetch_shareable(then: impl Fn(Option<&Shareable>) + Send + 'static) {
    crate::process::spawn_detached("signalframe-shareable", move || {
        let content = Shareable::now();
        then(Some(&content));
    });
}

/// Qué capturar.
#[derive(Clone, Debug)]
pub enum StreamTarget {
    Display { id: u32, cursor: bool },
    Window(u32),
    /// Sólo audio del sistema.
    SystemAudio,
}

/// Ajustes de una captura.
#[derive(Clone, Copy, Debug)]
pub struct StreamOptions {
    /// Tamaño del lienzo: la captura nunca es mayor.
    pub canvas: (f64, f64),
    /// Intervalo mínimo entre frames.
    pub interval: MediaTime,
    /// Frames por segundo cuando se usan los frames.
    pub max_fps: u32,
    pub pixel_format: u32,
    /// Con audio: frecuencia de muestreo (estéreo).
    pub audio_rate: Option<u32>,
    /// Sólo la pantalla pedida.
    pub exact_display: bool,
}

/// El usuario paró la captura (se conserva el código de ScreenCaptureKit).
pub const USER_STOPPED: isize = -3817;

/// Captura de pantalla, ventana o audio del sistema. Se detiene con `stop` o al soltarla.
pub struct ScreenStream {
    inner: crate::capture_win::Stream,
    display_id: Option<u32>,
}

impl ScreenStream {
    pub fn build(content: &Shareable, target: &StreamTarget, options: StreamOptions, handler: Arc<dyn SampleHandler>) -> Option<Self> {
        let display_id = match target {
            StreamTarget::Display { id, .. } => {
                let exact = content.displays.iter().find(|d| d.id == *id);
                let display = if options.exact_display { exact? } else { exact.or_else(|| content.displays.first())? };
                Some(display.id)
            }
            _ => None,
        };
        let target = match (target, display_id) {
            (StreamTarget::Display { cursor, .. }, Some(id)) => StreamTarget::Display { id, cursor: *cursor },
            (other, _) => other.clone(),
        };
        let inner = crate::capture_win::Stream::build(&target, options, handler)?;
        Some(Self { inner, display_id })
    }

    /// Arranca la captura. Si falla, [`Self::stopped_by_system`] lo indica.
    pub fn start(&self) {
        self.inner.start();
    }

    /// Pantalla que se captura (en capturas de pantalla).
    pub fn display_id(&self) -> Option<u32> {
        self.display_id
    }

    /// Código de error si la captura se detuvo sin pedirlo (o no llegó a arrancar).
    pub fn stopped_by_system(&self) -> Option<isize> {
        self.inner.stopped_by_system()
    }

    pub fn stop(&self) {
        self.inner.stop();
    }

    /// Cambia el intervalo mínimo entre frames sin reiniciar la captura.
    pub fn set_frame_interval(&self, interval: MediaTime) {
        self.inner.set_frame_interval(interval);
    }
}

impl Drop for ScreenStream {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---------- Cámaras y micrófonos ----------

/// Permiso de cámara (`video`) o micrófono.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Authorized,
    NotDetermined,
    Denied,
}

pub fn permission(video: bool) -> Permission {
    crate::capture_win::permission(video)
}

/// En Windows no hay diálogo: si está denegado se abre la página de privacidad
/// de Configuración. `then` recibe si ya está permitido.
pub fn request_permission(video: bool, then: impl Fn(bool) + Send + 'static) {
    let allowed = permission(video) != Permission::Denied;
    if !allowed {
        crate::shell::open_url(if video { "ms-settings:privacy-webcam" } else { "ms-settings:privacy-microphone" });
    }
    then(allowed);
}

/// Dispositivo de captura.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// Cámaras (`video`) o micrófonos disponibles.
pub fn list_devices(video: bool) -> Vec<Device> {
    crate::capture_win::list_devices(video)
}

/// Dispositivo predeterminado del sistema.
pub fn default_device(video: bool) -> Option<Device> {
    crate::capture_win::default_device(video)
}

/// Nombre de un micrófono por su id, aunque ahora esté desconectado (Windows
/// recuerda los que se han conectado alguna vez).
pub fn audio_device_name(id: &str) -> Option<String> {
    crate::capture_win::audio_device_name(id)
}

/// Identificador del dispositivo `id` (o del predeterminado) si está conectado.
pub fn connected_device_id(video: bool, id: Option<&str>) -> Option<String> {
    match id {
        Some(id) => list_devices(video).into_iter().find(|d| d.id == id).map(|d| d.id),
        None => default_device(video).map(|d| d.id),
    }
}

/// Un formato de vídeo que ofrece una cámara o capturadora.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    /// Código del formato de píxel (p. ej. «NV12», «YUY2», «MJPG»).
    pub pixel_format: String,
    /// Rangos de fps admitidos: (mínimo, máximo).
    pub rates: Vec<(f64, f64)>,
}

/// Formatos de vídeo de una cámara y el que tiene activo ahora mismo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VideoFormats {
    pub formats: Vec<VideoFormat>,
    /// Activo: ancho, alto y fps (`None` si nadie la tiene abierta).
    pub active: Option<(u32, u32, Option<f64>)>,
}

/// Formatos de vídeo que ofrece la cámara `id` (o la predeterminada). Vacío si no
/// está conectada. Puede tardar: fuera del hilo de la interfaz.
pub fn video_formats(id: Option<&str>) -> VideoFormats {
    crate::capture_win::video_formats(id)
}

/// Sesión de captura de cámara o micrófono.
pub struct CaptureSession {
    inner: crate::capture_win::Session,
}

impl CaptureSession {
    /// Abre `device_id` (o el predeterminado). Vídeo en NV12 o BGRA; audio en
    /// PCM float32 intercalado estéreo a `audio_rate`. `canvas`: alto y fps del
    /// lienzo, para elegir el formato de la cámara.
    pub fn build(
        video: bool,
        canvas: Option<(u32, u32)>,
        device_id: Option<&str>,
        pixel_format: u32,
        audio_rate: u32,
        handler: Arc<dyn SampleHandler>,
        debug: bool,
    ) -> Option<Self> {
        // Una cámara concreta: nunca otra en su lugar (se espera a que se conecte).
        // Un micro concreto que falta: el predeterminado, para no quedarse sin audio.
        let device = match device_id {
            Some(id) if video => list_devices(true).into_iter().find(|d| d.id == id)?,
            Some(id) => list_devices(false).into_iter().find(|d| d.id == id).or_else(|| default_device(false))?,
            None => default_device(video)?,
        };
        if debug {
            eprintln!("[captura] {} ({})", device.name, device.id);
        }
        let inner = crate::capture_win::Session::build(video, canvas, device, pixel_format, audio_rate, handler)?;
        Some(Self { inner })
    }

    /// Arranca la sesión.
    pub fn start(&self) {
        self.inner.start();
    }

    /// Para la sesión.
    pub fn stop(&self) {
        self.inner.stop();
    }

    pub fn is_running(&self) -> bool {
        self.inner.is_running()
    }

    /// ¿Sigue conectado el dispositivo abierto?
    pub fn device_connected(&self) -> bool {
        let id = self.device_id();
        list_devices(self.inner.video()).iter().any(|d| d.id == id)
    }

    /// Identificador del dispositivo abierto.
    pub fn device_id(&self) -> String {
        self.inner.device().id.clone()
    }
}

impl Drop for CaptureSession {
    fn drop(&mut self) {
        self.inner.stop();
    }
}

/// Escala con la que se captura una pantalla de `pixels` píxeles para un lienzo
/// `canvas`. En Windows la pantalla se captura a su tamaño nativo y es el
/// compositor quien la reduce, así que los recortes no cambian de escala.
pub fn capture_scale(_pixels: (f64, f64), _canvas: (f64, f64)) -> f64 {
    1.0
}
