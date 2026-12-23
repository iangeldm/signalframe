//! Configuración persistente: escenas, fuentes, destinos y ajustes de salida.

use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

mod filters;
pub use filters::{AudioFilter, AudioInputId, Ducking, ExtraAudio, ExtraAudioKind, FilterPreset, FilterSlot, Sound};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);
static NEXT_SAVE_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn next_save_seq() -> u64 {
    NEXT_SAVE_SEQ.fetch_add(1, Ordering::Relaxed)
}

pub fn new_id() -> u64 {
    let seed = NEXT_ID.load(Ordering::Relaxed);
    if seed == 0 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_micros() as u64)
            .unwrap_or(1);
        let _ = NEXT_ID.compare_exchange(0, now, Ordering::Relaxed, Ordering::Relaxed);
    }
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum Platform {
    YouTube,
    Twitch,
    Kick,
    Instagram,
    TikTok,
    X,
    Facebook,
    LinkedIn,
    Custom,
}

impl Platform {
    pub const ALL: [Platform; 9] = [
        Platform::YouTube,
        Platform::Twitch,
        Platform::Kick,
        Platform::Instagram,
        Platform::TikTok,
        Platform::X,
        Platform::Facebook,
        Platform::LinkedIn,
        Platform::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Platform::YouTube => "YouTube",
            Platform::Twitch => "Twitch",
            Platform::Kick => "Kick",
            Platform::Instagram => "Instagram",
            Platform::TikTok => "TikTok",
            Platform::X => "X",
            Platform::Facebook => "Facebook",
            Platform::LinkedIn => "LinkedIn",
            Platform::Custom => tr("RTMP personalizado", "Custom RTMP"),
        }
    }

    /// Servidor de ingesta por defecto. Vacío = el usuario debe pegarlo.
    pub fn default_server(self) -> &'static str {
        match self {
            Platform::YouTube => "rtmps://a.rtmps.youtube.com:443/live2",
            Platform::Twitch => "rtmps://live.twitch.tv:443/app",
            Platform::Kick => "rtmps://fa723fc1b171.global-contribute.live-video.net:443/app",
            Platform::Instagram => "rtmps://live-upload.instagram.com:443/rtmp",
            Platform::TikTok => "",
            Platform::X => "rtmps://va.pscp.tv:443/x",
            // Sólo acepta RTMPS: por RTMP sin cifrar rechaza la conexión.
            Platform::Facebook => "rtmps://live-api-s.facebook.com:443/rtmp",
            // Cada evento tiene su propio servidor.
            Platform::LinkedIn => "",
            Platform::Custom => "",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Platform::YouTube => tr(
                "YouTube Studio → Emitir en directo → Clave de emisión",
                "YouTube Studio → Go live → Stream key",
            ),
            Platform::Twitch => tr(
                "Panel de control del creador → Configuración → Emisión",
                "Creator Dashboard → Settings → Stream",
            ),
            Platform::Kick => "Dashboard → Settings → Stream URL & Key",
            Platform::Instagram => tr(
                "Instagram web → Crear → Vídeo en directo → Clave de stream",
                "Instagram web → Create → Live video → Stream key",
            ),
            Platform::TikTok => tr(
                "TikTok LIVE Studio / LIVE Producer → URL del servidor y clave (requiere acceso RTMP)",
                "TikTok LIVE Studio / LIVE Producer → Server URL and key (requires RTMP access)",
            ),
            Platform::X => tr(
                "Media Studio → Producer → Sources → RTMP (requiere Premium)",
                "Media Studio → Producer → Sources → RTMP (requires Premium)",
            ),
            Platform::Facebook => tr(
                "Live Producer → Software de streaming → Clave de transmisión",
                "Live Producer → Streaming software → Stream key",
            ),
            Platform::LinkedIn => tr(
                "LinkedIn → Eventos → tu evento → Media Studio → URL de ingesta y clave (cambian con cada evento)",
                "LinkedIn → Events → your event → Media Studio → Ingest URL and stream key (they change with each event)",
            ),
            Platform::Custom => tr("Cualquier servidor RTMP o RTMPS", "Any RTMP or RTMPS server"),
        }
    }

    /// Página web donde se prepara el directo.
    pub fn live_page(self) -> Option<&'static str> {
        match self {
            // Con sesión iniciada se usa `YouTubeAccount::live_page`.
            Platform::YouTube => Some("https://studio.youtube.com/"),
            // Con sesión iniciada se usa `User::edit_stream_info_url`.
            Platform::Twitch => Some("https://dashboard.twitch.tv/stream-manager"),
            Platform::Kick => Some("https://dashboard.kick.com/stream"),
            // Sin enlace directo a Live Producer: Crear → Vídeo en directo.
            Platform::Instagram => Some("https://www.instagram.com/"),
            Platform::TikTok => Some("https://livecenter.tiktok.com/producer"),
            Platform::X => Some("https://x.com/i/live-studio"),
            Platform::Facebook => Some("https://www.facebook.com/live/producer"),
            Platform::LinkedIn => Some("https://www.linkedin.com/events-admin/?ownerType=member"),
            Platform::Custom => None,
        }
    }

    /// Bitrate de vídeo máximo recomendado (kbps).
    pub fn max_bitrate_kbps(self) -> u32 {
        match self {
            Platform::YouTube => 51_000,
            Platform::Twitch => 8_500,
            Platform::Kick => 8_000,
            Platform::Instagram => 6_000,
            Platform::TikTok => 6_000,
            Platform::X => 12_000,
            // Lo que recomienda Facebook para 1080p a 60 fps.
            Platform::Facebook => 9_000,
            Platform::LinkedIn => 6_000,
            Platform::Custom => u32::MAX,
        }
    }

    /// Frecuencia del audio (Hz) que espera la plataforma. Instagram documenta
    /// 44,1 kHz; a 48 kHz la voz puede sonar más grave y lenta.
    pub fn audio_rate(self) -> u32 {
        match self {
            Platform::Instagram => 44_100,
            _ => 48_000,
        }
    }

    pub fn supports_hevc(self) -> bool {
        matches!(self, Platform::YouTube | Platform::Custom)
    }

    /// Formato que admite la plataforma, si este vídeo se sale de él (`None`:
    /// lo acepta). LinkedIn puede rechazar la señal que no lo cumple.
    pub fn video_limits_exceeded(self, (width, height): (u32, u32), fps: u32) -> Option<&'static str> {
        let fits = match self {
            Platform::LinkedIn => width * 9 == height * 16 && height <= 1080 && fps <= 30,
            _ => true,
        };
        (!fits).then(|| tr("16:9, hasta 1080p y 30 fps", "16:9, up to 1080p and 30 fps"))
    }

    /// Plataformas pensadas para vídeo vertical.
    pub fn is_vertical(self) -> bool {
        matches!(self, Platform::Instagram | Platform::TikTok)
    }
}

/// Lienzo de salida: el principal (horizontal) o el vertical opcional, que se
/// compone y codifica aparte con sus propias posiciones de fuentes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Canvas {
    #[default]
    Main,
    Vertical,
}

impl Canvas {
    pub const ALL: [Canvas; 2] = [Canvas::Main, Canvas::Vertical];

    pub fn label(self) -> &'static str {
        match self {
            Canvas::Main => "Horizontal",
            Canvas::Vertical => "Vertical",
        }
    }
}

/// Claves y tokens: cifrados en el archivo (DPAPI), en claro en memoria. Los
/// perfiles antiguos, sin cifrar, se leen igual y se cifran al guardar.
mod secret {
    use serde::{Deserialize, Deserializer, Serializer, ser::Error as _};

    pub fn serialize<S: Serializer>(value: &str, serializer: S) -> Result<S::Ok, S::Error> {
        if value.is_empty() {
            return serializer.serialize_str("");
        }
        let stored = ::platform::secret::protect(value).ok_or_else(|| S::Error::custom("DPAPI: no se pudo cifrar"))?;
        serializer.serialize_str(&stored)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
        let stored = String::deserialize(deserializer)?;
        Ok(::platform::secret::reveal(&stored).unwrap_or_else(|| {
            log::warn!("Una clave guardada es de otro usuario o equipo: hay que volver a ponerla");
            String::new()
        }))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Destination {
    pub id: u64,
    pub platform: Platform,
    pub name: String,
    pub enabled: bool,
    pub server: String,
    #[serde(with = "secret")]
    pub key: String,
    /// Lienzo que recibe (sólo cuenta con el lienzo vertical activado).
    #[serde(default)]
    pub canvas: Canvas,
    /// Twitch Enhanced Broadcasting: SignalFrame codifica las calidades que pide
    /// Twitch y las envía juntas por una sola conexión.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enhanced: bool,
    /// Con Enhanced Broadcasting, envía también el lienzo vertical (Dual Format).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enhanced_vertical: bool,
    /// Twitch: modo prueba (`bandwidthtest`). Twitch recibe la emisión pero no
    /// la publica ni avisa a los seguidores.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bandwidth_test: bool,
}

impl Destination {
    pub fn new(platform: Platform) -> Self {
        Self {
            id: new_id(),
            platform,
            name: platform.label().to_string(),
            enabled: false,
            server: platform.default_server().to_string(),
            key: String::new(),
            canvas: if platform.is_vertical() { Canvas::Vertical } else { Canvas::Main },
            enhanced: false,
            enhanced_vertical: false,
            bandwidth_test: false,
        }
    }

    /// Emisión de prueba de Twitch: no sale en directo.
    pub fn test_mode(&self) -> bool {
        self.platform == Platform::Twitch && self.bandwidth_test
    }

    /// El destino tal como se conecta: en modo prueba, la clave lleva
    /// `bandwidthtest=true` (también con Enhanced Broadcasting).
    pub fn for_stream(&self) -> Destination {
        let mut dest = self.clone();
        let key = dest.key.trim();
        if self.test_mode() && !key.contains("bandwidthtest") {
            let sep = if key.contains('?') { '&' } else { '?' };
            dest.key = format!("{key}{sep}bandwidthtest=true");
        }
        dest
    }

    /// Usa Enhanced Broadcasting (sólo Twitch, en el lienzo principal).
    pub fn uses_enhanced(&self, config: &Config) -> bool {
        self.platform == Platform::Twitch && self.enhanced && config.dest_canvas(self) == Canvas::Main
    }

    pub fn is_configured(&self) -> bool {
        !self.server.trim().is_empty() && !self.key.trim().is_empty()
    }

    /// Puesto a propósito en el lienzo vertical sin que su plataforma lo sea
    /// (una segunda señal de YouTube, por ejemplo): sólo tiene sentido con el
    /// lienzo vertical activo, que se enciende y apaga con él.
    pub fn needs_vertical(&self) -> bool {
        self.canvas == Canvas::Vertical && !self.platform.is_vertical()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncoderKind {
    /// H.264 por hardware (Media Foundation: NVENC, AMF o Quick Sync).
    H264Hardware,
    /// H.264 por software (Media Foundation, sin aceleración).
    H264Software,
    /// HEVC por hardware (Enhanced RTMP; sólo algunas plataformas).
    HevcHardware,
}

impl EncoderKind {
    pub const ALL: [EncoderKind; 3] =
        [EncoderKind::H264Hardware, EncoderKind::H264Software, EncoderKind::HevcHardware];

    pub fn label(self) -> &'static str {
        match self {
            EncoderKind::H264Hardware => "H.264 (GPU: NVENC / AMF / Quick Sync)",
            EncoderKind::H264Software => tr("H.264 (procesador)", "H.264 (CPU)"),
            EncoderKind::HevcHardware => "HEVC (GPU, Enhanced RTMP)",
        }
    }

    pub fn is_hevc(self) -> bool {
        matches!(self, EncoderKind::HevcHardware)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum H264Profile {
    Baseline,
    Main,
    High,
}

impl H264Profile {
    pub const ALL: [H264Profile; 3] = [H264Profile::Baseline, H264Profile::Main, H264Profile::High];
    pub fn label(self) -> &'static str {
        match self {
            H264Profile::Baseline => "Baseline",
            H264Profile::Main => "Main",
            H264Profile::High => "High",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RateControl {
    /// Bitrate constante (recomendado para streaming).
    Cbr,
    /// Bitrate medio con picos limitados.
    Abr,
}

impl RateControl {
    pub const ALL: [RateControl; 2] = [RateControl::Cbr, RateControl::Abr];
    pub fn label(self) -> &'static str {
        match self {
            RateControl::Cbr => tr("CBR (constante)", "CBR (constant)"),
            RateControl::Abr => tr("ABR (medio)", "ABR (average)"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordQuality {
    /// Reutiliza el vídeo ya codificado para el directo (sin segundo codificador).
    SameAsStream,
    /// Alta calidad en un codificador por hardware propio (recomendado).
    #[default]
    High,
    /// Calidad muy alta (archivos más grandes, máxima nitidez para texto y edición).
    Indistinguishable,
}

impl RecordQuality {
    pub const ALL: [RecordQuality; 3] =
        [RecordQuality::High, RecordQuality::Indistinguishable, RecordQuality::SameAsStream];

    pub fn label(self) -> &'static str {
        match self {
            RecordQuality::SameAsStream => tr("Igual que la emisión", "Same as stream"),
            RecordQuality::High => tr("Alta calidad (recomendado)", "High quality (recommended)"),
            RecordQuality::Indistinguishable => tr("Calidad muy alta (archivos grandes)", "Very high quality (large files)"),
        }
    }

    /// Calidad constante de VideoToolbox (`key_quality`, 0..1)
    /// para grabación local: mantiene QP bajo desde el primer fotograma clave.
    /// `None` cuando reutiliza el codificador de emisión.
    pub fn vt_quality(self) -> Option<f32> {
        match self {
            RecordQuality::SameAsStream => None,
            RecordQuality::High => Some(0.84),
            RecordQuality::Indistinguishable => Some(0.92),
        }
    }

    /// Bitrate objetivo de respaldo (y para metadatos FLV/MP4) escalado según resolución y fps.
    /// `None` cuando reutiliza el codificador de emisión.
    pub fn bitrate_kbps(self, width: u32, height: u32, fps: u32) -> Option<u32> {
        let base = match self {
            RecordQuality::SameAsStream => return None,
            RecordQuality::High => 18_000.0,
            RecordQuality::Indistinguishable => 35_000.0,
        };
        let pixels = (f64::from(width.max(1)) * f64::from(height.max(1))) / (1920.0 * 1080.0);
        let rate = (f64::from(fps.max(1)) / 30.0).powf(0.7);
        let kbps = (base * pixels * rate / 500.0).round() as u32 * 500;
        Some(kbps.clamp(4_000, 120_000))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordCodec {
    /// HEVC (H.265) por hardware: mejor definición en texto y archivos más pequeños.
    #[default]
    Hevc,
    /// H.264 por hardware: máxima compatibilidad en cualquier reproductor o app.
    H264,
}

impl RecordCodec {
    pub const ALL: [RecordCodec; 2] = [RecordCodec::Hevc, RecordCodec::H264];

    pub fn label(self) -> &'static str {
        match self {
            RecordCodec::Hevc => tr("HEVC (H.265, recomendado)", "HEVC (H.265, recommended)"),
            RecordCodec::H264 => tr("H.264 (máxima compatibilidad)", "H.264 (maximum compatibility)"),
        }
    }

    pub fn encoder_kind(self) -> EncoderKind {
        match self {
            RecordCodec::Hevc => EncoderKind::HevcHardware,
            RecordCodec::H264 => EncoderKind::H264Hardware,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Limita sólo el preview a 30 fps, también en directo.
    pub eco_preview: bool,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self { width: 1920, height: 1080, fps: 30, eco_preview: true }
    }
}

/// Resoluciones del lienzo con su nombre en español y en inglés. `iter()` da
/// `(ancho, alto, nombre)` con el nombre en el idioma actual.
#[derive(Clone, Copy)]
pub struct Resolutions(&'static [(u32, u32, &'static str, &'static str)]);

impl Resolutions {
    pub fn iter(self) -> impl Iterator<Item = (&'static u32, &'static u32, &'static str)> {
        self.0.iter().map(|(w, h, es, en)| (w, h, tr(es, en)))
    }
}

pub const RESOLUTIONS: Resolutions = Resolutions(&[
    (1280, 720, "1280×720 (720p)", "1280×720 (720p)"),
    (1920, 1080, "1920×1080 (1080p)", "1920×1080 (1080p)"),
    (2560, 1440, "2560×1440 (1440p)", "2560×1440 (1440p)"),
    (3840, 2160, "3840×2160 (4K)", "3840×2160 (4K)"),
    (720, 1280, "720×1280 (vertical 720p)", "720×1280 (vertical 720p)"),
    (1080, 1920, "1080×1920 (vertical 1080p)", "1080×1920 (vertical 1080p)"),
    (1080, 1080, "1080×1080 (cuadrado)", "1080×1080 (square)"),
]);

pub const FRAME_RATES: [u32; 5] = [24, 25, 30, 50, 60];

/// Segundo lienzo, vertical, que se emite a la vez que el principal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VerticalSettings {
    pub enabled: bool,
    pub width: u32,
    pub height: u32,
    pub bitrate_kbps: u32,
}

impl Default for VerticalSettings {
    fn default() -> Self {
        Self { enabled: false, width: 1080, height: 1920, bitrate_kbps: 6000 }
    }
}

pub const VERTICAL_RESOLUTIONS: [(u32, u32, &str); 3] = [
    (720, 1280, "720×1280 (720p)"),
    (1080, 1920, "1080×1920 (1080p)"),
    (1080, 1350, "1080×1350 (4:5)"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionKind {
    /// Cambio instantáneo.
    Cut,
    /// Fundido cruzado entre las dos escenas.
    #[default]
    Fade,
    /// La escena saliente se funde a negro y la entrante aparece desde negro.
    FadeToBlack,
    /// La escena entrante empuja a la saliente hacia la izquierda.
    Slide,
}

impl TransitionKind {
    pub const ALL: [TransitionKind; 4] =
        [TransitionKind::Cut, TransitionKind::Fade, TransitionKind::FadeToBlack, TransitionKind::Slide];

    pub fn label(self) -> &'static str {
        match self {
            TransitionKind::Cut => tr("Corte", "Cut"),
            TransitionKind::Fade => tr("Fundido", "Fade"),
            TransitionKind::FadeToBlack => tr("Fundido a negro", "Fade to black"),
            TransitionKind::Slide => tr("Deslizar", "Slide"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransitionSettings {
    pub kind: TransitionKind,
    pub duration_ms: u32,
}

impl Default for TransitionSettings {
    fn default() -> Self {
        Self { kind: TransitionKind::Fade, duration_ms: 300 }
    }
}

pub const TRANSITION_DURATIONS: [u32; 6] = [150, 300, 500, 750, 1000, 1500];

impl TransitionSettings {
    /// Duración efectiva (cero para el corte).
    pub fn duration(&self) -> std::time::Duration {
        match self.kind {
            TransitionKind::Cut => std::time::Duration::ZERO,
            _ => std::time::Duration::from_millis(self.duration_ms.clamp(50, 5000) as u64),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputSettings {
    pub encoder: EncoderKind,
    pub rate_control: RateControl,
    pub profile: H264Profile,
    pub video_bitrate_kbps: u32,
    pub keyframe_interval_sec: u32,
    pub audio_bitrate_kbps: u32,
    pub record_dir: String,
    pub record_quality: RecordQuality,
    pub record_codec: RecordCodec,
    /// Reintentar la conexión automáticamente si un destino se cae.
    pub auto_reconnect: bool,
    /// Reintentos de la conexión de Twitch Enhanced antes de pedir a Twitch
    /// otra configuración. Los demás destinos reintentan mientras dure el directo.
    pub max_reconnect_attempts: u32,
    /// Baja el bitrate de vídeo mientras algún destino está saturado y lo
    /// recupera poco a poco cuando la red se normaliza.
    pub dynamic_bitrate: bool,
}

impl Default for OutputSettings {
    fn default() -> Self {
        let record_dir = dirs::video_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(std::env::temp_dir)
            .to_string_lossy()
            .to_string();
        Self {
            encoder: EncoderKind::H264Hardware,
            rate_control: RateControl::Cbr,
            profile: H264Profile::High,
            video_bitrate_kbps: 6000,
            keyframe_interval_sec: 2,
            audio_bitrate_kbps: 160,
            record_dir,
            record_quality: RecordQuality::High,
            record_codec: RecordCodec::Hevc,
            auto_reconnect: true,
            // ≈10 minutos de reintentos (ver `output::retry_delay`).
            max_reconnect_attempts: 60,
            dynamic_bitrate: true,
        }
    }
}

/// Los que admite el codificador AAC de Windows (Media Foundation llega a 192).
pub const AUDIO_BITRATES: [u32; 4] = [96, 128, 160, 192];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub mic_enabled: bool,
    /// uniqueID del dispositivo; None = micrófono por defecto del sistema.
    pub mic_device: Option<String>,
    pub mic_volume: f32,
    pub mic_muted: bool,
    /// Filtro de graves y compresor en el micrófono (evitan los golpes de aire
    /// y que la voz sature al acercarse o subir el tono).
    ///
    /// Es el ajuste rápido: con filtros propios (`mic_filters`) no se aplica.
    pub voice_processing: bool,
    pub system_enabled: bool,
    pub system_volume: f32,
    pub system_muted: bool,
    /// Filtros de cada entrada, en orden.
    pub mic_filters: Vec<FilterSlot>,
    pub system_filters: Vec<FilterSlot>,
    /// Aplicaciones sueltas y otros micrófonos.
    pub extras: Vec<ExtraAudio>,
    /// Bajar el sonido del juego al hablar.
    pub ducking: Ducking,
    /// El micro sólo suena con el atajo «Pulsar para hablar» mantenido.
    pub push_to_talk: bool,
    /// Sonidos que se disparan con un botón o un atajo.
    pub sounds: Vec<Sound>,
    /// Los sonidos se oyen también en los auriculares de quien emite.
    pub hear_sounds: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            mic_enabled: true,
            mic_device: None,
            mic_volume: 1.0,
            mic_muted: false,
            voice_processing: true,
            // Desactivado de serie: requiere el permiso de grabación de pantalla y
            // es mejor pedirlo cuando el usuario lo activa, no al primer arranque.
            system_enabled: false,
            system_volume: 1.0,
            system_muted: false,
            mic_filters: Vec::new(),
            system_filters: Vec::new(),
            extras: Vec::new(),
            ducking: Ducking::default(),
            push_to_talk: false,
            sounds: Vec::new(),
            hear_sounds: true,
        }
    }
}

/// Milisegundos desde la época UNIX (reloj de pared: sobrevive a reinicios de la app).
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Tipografía de la cuenta atrás. Todas usan cifras de ancho fijo para que el
/// número no «baile» al cambiar cada segundo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownFont {
    #[default]
    System,
    Rounded,
    Serif,
    Mono,
}

impl CountdownFont {
    pub const ALL: [CountdownFont; 4] =
        [CountdownFont::System, CountdownFont::Rounded, CountdownFont::Serif, CountdownFont::Mono];
    pub fn label(self) -> &'static str {
        match self {
            CountdownFont::System => tr("Sistema", "System"),
            CountdownFont::Rounded => tr("Redondeada", "Rounded"),
            CountdownFont::Serif => "Serif",
            CountdownFont::Mono => tr("Monoespaciada", "Monospaced"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownWeight {
    Regular,
    Semibold,
    #[default]
    Bold,
    Black,
}

impl CountdownWeight {
    pub const ALL: [CountdownWeight; 4] =
        [CountdownWeight::Regular, CountdownWeight::Semibold, CountdownWeight::Bold, CountdownWeight::Black];
    pub fn label(self) -> &'static str {
        match self {
            CountdownWeight::Regular => tr("Normal", "Regular"),
            CountdownWeight::Semibold => tr("Seminegrita", "Semibold"),
            CountdownWeight::Bold => tr("Negrita", "Bold"),
            CountdownWeight::Black => tr("Extra negrita", "Black"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownFormat {
    /// H:MM:SS si queda al menos una hora; si no, MM:SS.
    #[default]
    Auto,
    HoursMinutesSeconds,
    MinutesSeconds,
    Seconds,
}

impl CountdownFormat {
    pub const ALL: [CountdownFormat; 4] = [
        CountdownFormat::Auto,
        CountdownFormat::HoursMinutesSeconds,
        CountdownFormat::MinutesSeconds,
        CountdownFormat::Seconds,
    ];
    pub fn label(self) -> &'static str {
        match self {
            CountdownFormat::Auto => tr("Automático", "Automatic"),
            CountdownFormat::HoursMinutesSeconds => "HH:MM:SS",
            CountdownFormat::MinutesSeconds => "MM:SS",
            CountdownFormat::Seconds => tr("Segundos", "Seconds"),
        }
    }

    pub fn format(self, secs: u64) -> String {
        let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
        match self {
            CountdownFormat::Auto if h > 0 => format!("{h}:{m:02}:{s:02}"),
            CountdownFormat::Auto => format!("{m:02}:{s:02}"),
            CountdownFormat::HoursMinutesSeconds => format!("{h:02}:{m:02}:{s:02}"),
            CountdownFormat::MinutesSeconds => format!("{:02}:{s:02}", secs / 60),
            CountdownFormat::Seconds => secs.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CountdownStyle {
    /// Tamaño de letra en píxeles de lienzo.
    pub size: f32,
    pub rgb: u32,
    pub font: CountdownFont,
    pub weight: CountdownWeight,
    pub format: CountdownFormat,
    /// Texto delante del tiempo, p. ej. «Empezamos en ».
    pub prefix: String,
    /// Texto al llegar a cero; vacío = se queda el tiempo a cero.
    pub end_text: String,
    /// Caja redondeada detrás del texto.
    pub background: bool,
    pub bg_rgb: u32,
    pub bg_opacity: f32,
    pub bg_radius: f32,
    pub bg_padding: f32,
}

impl Default for CountdownStyle {
    fn default() -> Self {
        Self {
            size: 120.0,
            rgb: 0xFFFFFF,
            font: CountdownFont::default(),
            weight: CountdownWeight::default(),
            format: CountdownFormat::default(),
            prefix: String::new(),
            end_text: String::new(),
            background: true,
            bg_rgb: 0x000000,
            bg_opacity: 0.6,
            bg_radius: 28.0,
            bg_padding: 36.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownState {
    /// Parada: muestra la duración completa.
    #[default]
    Stopped,
    /// En marcha: llega a cero en este instante (ms UNIX).
    Running { ends_at_ms: u64 },
    Paused { remaining_ms: u64 },
}

/// Mayor duración admitida: 99:59:59.
pub const COUNTDOWN_MAX_SECS: u64 = 99 * 3600 + 59 * 60 + 59;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Countdown {
    pub duration_secs: u64,
    pub state: CountdownState,
    pub style: CountdownStyle,
    /// Se pone en marcha al pasar a verse (mostrarla o cambiar a su escena).
    pub auto_start: bool,
    /// Vuelve a la duración completa al pasar a verse.
    pub auto_reset: bool,
}

impl Default for Countdown {
    fn default() -> Self {
        Self {
            duration_secs: 5 * 60,
            state: CountdownState::Stopped,
            style: CountdownStyle::default(),
            auto_start: true,
            auto_reset: true,
        }
    }
}

impl Countdown {
    pub fn remaining_ms(&self, now: u64) -> u64 {
        match self.state {
            CountdownState::Stopped => self.duration_secs.saturating_mul(1000),
            CountdownState::Running { ends_at_ms } => ends_at_ms.saturating_sub(now),
            CountdownState::Paused { remaining_ms } => remaining_ms,
        }
    }

    /// Segundos a mostrar: se redondea hacia arriba, así el cero sólo aparece al terminar.
    pub fn remaining_secs(&self, now: u64) -> u64 {
        self.remaining_ms(now).div_ceil(1000)
    }

    pub fn is_running(&self, now: u64) -> bool {
        matches!(self.state, CountdownState::Running { .. }) && self.remaining_ms(now) > 0
    }

    pub fn is_finished(&self, now: u64) -> bool {
        !matches!(self.state, CountdownState::Stopped) && self.remaining_ms(now) == 0
    }

    /// Arranca o reanuda. Si ya había terminado, vuelve a empezar desde la duración completa.
    pub fn start(&mut self, now: u64) {
        let remaining = match self.state {
            CountdownState::Running { .. } if self.is_running(now) => return,
            CountdownState::Paused { remaining_ms } if remaining_ms > 0 => remaining_ms,
            _ => self.duration_secs.saturating_mul(1000),
        };
        self.state = CountdownState::Running { ends_at_ms: now.saturating_add(remaining) };
    }

    pub fn pause(&mut self, now: u64) {
        if self.is_running(now) {
            self.state = CountdownState::Paused { remaining_ms: self.remaining_ms(now) };
        }
    }

    pub fn toggle(&mut self, now: u64) {
        if self.is_running(now) { self.pause(now) } else { self.start(now) }
    }

    pub fn reset(&mut self) {
        self.state = CountdownState::Stopped;
    }

    /// Lo que hace al pasar a verse, según `auto_reset` y `auto_start`.
    pub fn on_shown(&mut self, now: u64) {
        if self.auto_reset {
            self.reset();
        }
        if self.auto_start {
            self.start(now);
        }
    }

    /// Sólo el tiempo, sin prefijo ni texto final.
    pub fn clock_text(&self, now: u64) -> String {
        self.style.format.format(self.remaining_secs(now))
    }

    /// El prefijo (si lo hay) y el tiempo, separados por un espacio.
    fn with_prefix(&self, clock: String) -> String {
        match self.style.prefix.trim_end() {
            "" => clock,
            prefix => format!("{prefix} {clock}"),
        }
    }

    /// Lo que se ve en pantalla en el instante `now`.
    pub fn display_text(&self, now: u64) -> String {
        if self.is_finished(now) && !self.style.end_text.trim().is_empty() {
            return self.style.end_text.clone();
        }
        self.with_prefix(self.clock_text(now))
    }

    /// Textos que determinan el tamaño de la caja: la duración completa y el texto final.
    pub fn layout_texts(&self) -> Vec<String> {
        let mut texts = vec![self.with_prefix(self.style.format.format(self.duration_secs))];
        if !self.style.end_text.trim().is_empty() {
            texts.push(self.style.end_text.clone());
        }
        texts
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SourceKind {
    Display {
        display_id: u32,
        show_cursor: bool,
        /// UUID de la pantalla. El id cambia si se apaga y vuelve (un monitor que
        /// se suspende, otro cable): con el UUID se vuelve a encontrar.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        uuid: Option<String>,
    },
    Window { window_id: u32, title: String },
    Camera { device_id: String },
    Image { path: String },
    /// Archivo de vídeo; su audio entra en la mezcla salvo que esté silenciado.
    Video {
        path: String,
        #[serde(default = "yes")]
        looping: bool,
        #[serde(default)]
        muted: bool,
    },
    Color { rgb: u32 },
    Text { text: String, size: f32, rgb: u32 },
    Countdown(Countdown),
    /// «Chat individual»: el mensaje elegido en el panel de chat para mostrarlo en el directo.
    Chat(ChatOverlayStyle),
    /// «Chat»: los últimos mensajes de las plataformas elegidas.
    ChatFeed(ChatFeed),
    /// Página web (overlays, alertas). Sólo se carga mientras se ve.
    Browser(BrowserSource),
    /// Suscripciones y regalos de Twitch: sólo salen en la emisión de Twitch.
    TwitchAlerts(TwitchAlertStyle),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserSource {
    /// URL http(s) o ruta de un archivo HTML local.
    pub url: String,
    /// Tamaño de la página en píxeles CSS.
    pub width: u32,
    pub height: u32,
    /// Fotogramas por segundo a los que se captura la página.
    pub fps: u32,
    /// Espacia las instantáneas de páginas estáticas (opcional por la latencia).
    pub adaptive_fps: bool,
    /// CSS que se inyecta en la página (fondo transparente por defecto).
    pub css: String,
    /// El sonido de la página no entra en la mezcla (sigue oyéndose en local).
    pub muted: bool,
}

/// Uuid de pantalla guardado por versiones anteriores para Windows: el nombre
/// de GDI (`\\.\DISPLAY1`), que cambia al reordenar las pantallas.
pub fn legacy_display_uuid(uuid: &str) -> bool {
    uuid.starts_with(r"\\.\")
}

pub const BROWSER_DEFAULT_CSS: &str = "body { background-color: rgba(0, 0, 0, 0); margin: 0 auto; overflow: hidden; }";
pub const BROWSER_FPS: [u32; 5] = [10, 15, 24, 30, 60];

impl Default for BrowserSource {
    fn default() -> Self {
        Self { url: String::new(), width: 1920, height: 1080, fps: 30, adaptive_fps: false, css: BROWSER_DEFAULT_CSS.into(), muted: false }
    }
}

impl BrowserSource {
    /// URL lista para cargar: añade `https://` si falta y acepta rutas locales.
    pub fn resolved_url(&self) -> Option<String> {
        let url = self.url.trim();
        if url.is_empty() {
            return None;
        }
        // Rutas locales: `C:\…`, `C:/…`, `\\servidor\…` o `~\…` (carpeta del usuario).
        let bytes = url.as_bytes();
        let drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
        if drive || url.starts_with("\\\\") || url.starts_with('~') {
            let path = if let Some(rest) = url.strip_prefix("~/").or_else(|| url.strip_prefix("~\\")) {
                dirs::home_dir()?.join(rest).to_string_lossy().to_string()
            } else {
                url.to_string()
            };
            let path = path.replace('\\', "/");
            return Some(match path.strip_prefix("//") {
                Some(unc) => format!("file://{unc}"),
                None => format!("file:///{path}"),
            });
        }
        if url.contains("://") || url.starts_with("about:") || url.starts_with("data:") {
            return Some(url.to_string());
        }
        Some(format!("https://{url}"))
    }
}

/// Forma de la máscara de una fuente.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mask {
    #[default]
    None,
    Rounded,
    Circle,
}

impl Mask {
    pub const ALL: [Mask; 3] = [Mask::None, Mask::Rounded, Mask::Circle];

    pub fn label(self) -> &'static str {
        match self {
            Mask::None => tr("Rectangular", "Rectangle"),
            Mask::Rounded => tr("Esquinas redondeadas", "Rounded corners"),
            Mask::Circle => tr("Círculo", "Circle"),
        }
    }
}

/// Efectos de las fuentes con imagen: quitar el fondo (cámara), máscara,
/// borde y sombra. Se aplican en la GPU al componer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    /// Recorta a la persona con Vision (sin croma).
    pub remove_background: bool,
    /// Recorte más ligero: la mitad de CPU a cambio de bordes algo peores.
    pub fast_cutout: bool,
    pub mask: Mask,
    /// Radio de las esquinas redondeadas, en píxeles de lienzo.
    pub radius: f32,
    /// Grosor del borde en píxeles de lienzo (0 = sin borde).
    pub border_width: f32,
    pub border_rgb: u32,
    pub shadow: bool,
    /// Croma: el color que se vuelve transparente.
    pub chroma: Option<ChromaKey>,
    /// Corrección de color. −1 a 1; 0 no cambia nada.
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    /// Espejo horizontal (la cámara, como en un espejo).
    pub mirror: bool,
}

/// Croma de una fuente (0 a 1 cada ajuste).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChromaKey {
    pub rgb: u32,
    /// Cuánto puede alejarse un color del de croma y seguir siendo fondo.
    pub similarity: f32,
    /// Anchura del borde entre fondo y figura.
    pub smoothness: f32,
    /// Quita el reflejo del color de croma en la figura.
    pub spill: f32,
}

impl Default for ChromaKey {
    fn default() -> Self {
        Self { rgb: 0x00B140, similarity: 0.4, smoothness: 0.08, spill: 0.1 }
    }
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            remove_background: false,
            fast_cutout: false,
            mask: Mask::None,
            radius: 32.0,
            border_width: 0.0,
            border_rgb: 0xFFFFFF,
            shadow: false,
            chroma: None,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            mirror: false,
        }
    }
}

impl Effects {
    pub fn is_default(&self) -> bool {
        *self == Effects::default()
    }
}

/// Posición, tamaño, recorte y visibilidad de una fuente en un lienzo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub crop: Crop,
    #[serde(default = "yes")]
    pub visible: bool,
}

impl Layout {
    /// Lleva una caja del lienzo `from` al lienzo `to` encajando el primero
    /// entero en el segundo (centrado, sin deformar).
    pub fn mapped(&self, from: (u32, u32), to: (u32, u32)) -> Layout {
        let (fw, fh) = (from.0.max(1) as f32, from.1.max(1) as f32);
        let ((ox, oy, _, _), scale) = contain((0.0, 0.0, to.0 as f32, to.1 as f32), (fw, fh));
        Layout {
            x: (ox + self.x * scale).round(),
            y: (oy + self.y * scale).round(),
            w: (self.w * scale).round().max(1.0),
            h: (self.h * scale).round().max(1.0),
            ..*self
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatOverlayStyle {
    /// Tamaño de letra del mensaje en píxeles de lienzo (el nombre va algo menor).
    pub size: f32,
    pub font: CountdownFont,
    pub rgb: u32,
    /// Color del nombre; sin él, el del autor.
    pub name_rgb: Option<u32>,
    /// Logo de la plataforma junto al nombre.
    pub logo: bool,
    pub bg_rgb: u32,
    pub bg_opacity: f32,
    pub bg_radius: f32,
    /// Segundos hasta que se quita solo; 0, se queda.
    pub hide_secs: u32,
}

impl ChatOverlayStyle {
    const SIZE: f32 = 40.0;
    /// Tamaño por defecto anterior. No se puede cambiar desde la interfaz, así
    /// que una fuente guardada con él se pasa al actual.
    const OLD_SIZE: f32 = 34.0;
    /// Lo más que puede tardar en quitarse solo.
    pub const MAX_HIDE_SECS: u32 = 600;
}

impl Default for ChatOverlayStyle {
    fn default() -> Self {
        Self {
            size: ChatOverlayStyle::SIZE,
            font: CountdownFont::default(),
            rgb: 0xFFFFFF,
            name_rgb: None,
            logo: true,
            bg_rgb: 0x101116,
            bg_opacity: 0.92,
            bg_radius: 22.0,
            hide_secs: 0,
        }
    }
}

/// Qué chats muestra una fuente «Chat».
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatPlatforms {
    #[default]
    /// Todas. Se llama así en los perfiles guardados desde que eran dos.
    Both,
    Twitch,
    YouTube,
    Kick,
}

impl ChatPlatforms {
    pub const ALL: [ChatPlatforms; 4] =
        [ChatPlatforms::Both, ChatPlatforms::Twitch, ChatPlatforms::YouTube, ChatPlatforms::Kick];

    pub fn label(self) -> &'static str {
        match self {
            ChatPlatforms::Both => tr("Todos", "All"),
            ChatPlatforms::Twitch => "Twitch",
            ChatPlatforms::YouTube => "YouTube",
            ChatPlatforms::Kick => "Kick",
        }
    }

    pub fn includes(self, platform: Platform) -> bool {
        match self {
            ChatPlatforms::Both => true,
            ChatPlatforms::Twitch => platform == Platform::Twitch,
            ChatPlatforms::YouTube => platform == Platform::YouTube,
            ChatPlatforms::Kick => platform == Platform::Kick,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatBackground {
    None,
    /// Una caja por mensaje.
    #[default]
    Bubbles,
    /// Una sola caja del tamaño de la fuente.
    Panel,
}

impl ChatBackground {
    pub const ALL: [ChatBackground; 3] = [ChatBackground::Bubbles, ChatBackground::Panel, ChatBackground::None];

    pub fn label(self) -> &'static str {
        match self {
            ChatBackground::None => tr("Sin fondo", "No background"),
            ChatBackground::Bubbles => tr("Burbujas", "Bubbles"),
            ChatBackground::Panel => "Panel",
        }
    }
}

/// Fuente «Chat». Las medidas van en píxeles de lienzo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatFeed {
    pub platforms: ChatPlatforms,
    /// Tamaño de letra.
    pub size: f32,
    pub font: CountdownFont,
    pub rgb: u32,
    /// Color de los nombres; sin él, el de cada autor.
    pub name_rgb: Option<u32>,
    /// Logo de la plataforma delante de cada mensaje.
    pub logos: bool,
    /// Sombra del texto, para que se lea sin fondo.
    pub shadow: bool,
    pub background: ChatBackground,
    pub bg_rgb: u32,
    pub bg_opacity: f32,
    pub bg_radius: f32,
    /// Separación entre mensajes.
    pub gap: f32,
}

impl Default for ChatFeed {
    fn default() -> Self {
        Self {
            platforms: ChatPlatforms::default(),
            size: 28.0,
            font: CountdownFont::default(),
            rgb: 0xFFFFFF,
            name_rgb: None,
            logos: true,
            shadow: false,
            background: ChatBackground::default(),
            bg_rgb: 0x101116,
            bg_opacity: 0.8,
            bg_radius: 14.0,
            gap: 8.0,
        }
    }
}

/// Lo que cambia un estilo respecto al de por defecto.
pub type ChatPreset = fn(ChatFeed) -> ChatFeed;

impl ChatFeed {
    /// Estilos listos para usar, con su nombre.
    pub const PRESETS: [(&'static str, ChatPreset); 4] = [
        ("Burbujas", |base| base),
        ("Panel", |base| ChatFeed { background: ChatBackground::Panel, bg_opacity: 0.65, bg_radius: 20.0, gap: 10.0, ..base }),
        ("Transparente", |base| ChatFeed { background: ChatBackground::None, shadow: true, gap: 4.0, ..base }),
        ("Claro", |base| ChatFeed {
            rgb: 0x1B1C22,
            name_rgb: Some(0x6D28D9),
            bg_rgb: 0xFFFFFF,
            bg_opacity: 0.94,
            bg_radius: 18.0,
            ..base
        }),
    ];

    /// La fuente con un estilo de `PRESETS`. Conserva las plataformas, el tamaño
    /// de letra y los logos.
    pub fn with_preset(&self, preset: ChatPreset) -> ChatFeed {
        preset(ChatFeed { platforms: self.platforms, size: self.size, logos: self.logos, ..ChatFeed::default() })
    }
}

/// Mensaje para las fuentes «Chat». Es estado de la sesión: no se guarda.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    pub platform: Platform,
    pub content: std::sync::Arc<ChatHighlight>,
}

/// Mensaje del chat que se está mostrando en el directo. Es estado de la
/// sesión: no se guarda ni entra en deshacer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatHighlight {
    /// Identifica el mensaje: si sólo cambia lo demás (llega el avatar), no
    /// vuelve a animarse.
    pub key: u64,
    pub platform: Option<Platform>,
    pub name: String,
    pub color: u32,
    /// Super Chat: su color de fondo; todo el texto va entonces en `color`.
    pub background: Option<u32>,
    pub text: String,
    /// Foto del autor (los bytes del archivo).
    pub avatar: Option<std::sync::Arc<[u8]>>,
    /// Emojis con imagen: qué parte de `text` sustituyen (en bytes) y su archivo.
    pub emotes: Vec<(std::ops::Range<usize>, std::sync::Arc<Vec<u8>>)>,
}

/// De qué avisa una alerta de Twitch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TwitchAlertEvent {
    #[default]
    Subscription,
    /// Renueva su suscripción.
    Resubscription,
    /// Regala una o varias suscripciones.
    Gift,
}

/// Fuente «Alertas de Twitch»: las suscripciones y los regalos, sólo en la
/// emisión de Twitch. Las medidas van en píxeles de lienzo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TwitchAlertStyle {
    /// Tamaño de letra del nombre (el resto va en proporción).
    pub size: f32,
    pub font: CountdownFont,
    pub rgb: u32,
    pub bg_rgb: u32,
    pub bg_opacity: f32,
    /// Lo que se queda cada alerta a la vista.
    pub duration_secs: u32,
    /// El mensaje que escribe quien se suscribe.
    pub message: bool,
    pub subscriptions: bool,
    pub resubscriptions: bool,
    pub gifts: bool,
}

impl Default for TwitchAlertStyle {
    fn default() -> Self {
        Self {
            size: 40.0,
            font: CountdownFont::default(),
            rgb: 0xFFFFFF,
            bg_rgb: 0x9146FF,
            bg_opacity: 1.0,
            duration_secs: 8,
            message: true,
            subscriptions: true,
            resubscriptions: true,
            gifts: true,
        }
    }
}

impl TwitchAlertStyle {
    pub const DURATION_SECS: std::ops::RangeInclusive<u32> = 2..=60;

    pub fn shows(&self, event: TwitchAlertEvent) -> bool {
        match event {
            TwitchAlertEvent::Subscription => self.subscriptions,
            TwitchAlertEvent::Resubscription => self.resubscriptions,
            TwitchAlertEvent::Gift => self.gifts,
        }
    }
}

/// Alerta de Twitch que se está mostrando. Es estado de la sesión: no se guarda.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TwitchAlert {
    /// Identifica la alerta: si sólo cambia lo demás (llega el avatar), no
    /// vuelve a animarse.
    pub key: u64,
    pub event: TwitchAlertEvent,
    pub name: String,
    /// El del autor en el chat: su círculo, si no hay foto.
    pub color: u32,
    /// «Suscripción de nivel 1 · 5 meses», «Regala 5 suscripciones»…
    pub title: String,
    /// Lo que ha escrito (puede estar vacío).
    pub text: String,
    pub avatar: Option<std::sync::Arc<[u8]>>,
    /// Emojis con imagen: qué parte de `text` sustituyen (en bytes) y su archivo.
    pub emotes: Vec<(std::ops::Range<usize>, std::sync::Arc<Vec<u8>>)>,
    /// Prueba desde el editor de la fuente: se ve en el preview, pero no se emite.
    pub test: bool,
}

impl SourceKind {
    /// Sólo sale en la emisión de Twitch (y en el preview, marcada).
    pub fn twitch_only(&self) -> bool {
        matches!(self, SourceKind::TwitchAlerts(_))
    }

    /// Las fuentes con contenido propio admiten recorte. El color sólido no tiene
    /// imagen y la cuenta atrás cambia de tamaño según el texto que muestra.
    pub fn supports_crop(&self) -> bool {
        !matches!(
            self,
            SourceKind::Color { .. }
                | SourceKind::Countdown(_)
                | SourceKind::Chat(_)
                | SourceKind::ChatFeed(_)
                | SourceKind::TwitchAlerts(_)
        )
    }

    /// Fuentes con imagen propia: admiten máscara, borde y sombra.
    pub fn supports_effects(&self) -> bool {
        matches!(
            self,
            SourceKind::Display { .. }
                | SourceKind::Window { .. }
                | SourceKind::Camera { .. }
                | SourceKind::Image { .. }
                | SourceKind::Video { .. }
                | SourceKind::Browser(_)
        )
    }

    /// Quitar el fondo sólo tiene sentido con una persona delante de la cámara.
    pub fn supports_background_removal(&self) -> bool {
        matches!(self, SourceKind::Camera { .. } | SourceKind::Video { .. })
    }

    pub fn type_label(&self) -> &'static str {
        match self {
            SourceKind::Display { .. } => tr("Pantalla", "Screen"),
            SourceKind::Window { .. } => tr("Ventana", "Window"),
            SourceKind::Camera { .. } => tr("Dispositivo de vídeo", "Video device"),
            SourceKind::Image { .. } => tr("Imagen", "Image"),
            SourceKind::Video { .. } => tr("Vídeo", "Video"),
            SourceKind::Color { .. } => "Color",
            SourceKind::Text { .. } => tr("Texto", "Text"),
            SourceKind::Countdown(_) => tr("Cuenta atrás", "Countdown"),
            SourceKind::Chat(_) => tr("Chat individual", "Chat message"),
            SourceKind::ChatFeed(_) => "Chat",
            SourceKind::Browser(_) => tr("Navegador", "Browser"),
            SourceKind::TwitchAlerts(_) => tr("Alertas de Twitch", "Twitch alerts"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub id: u64,
    pub name: String,
    pub kind: SourceKind,
    pub visible: bool,
    pub locked: bool,
    /// Rectángulo en coordenadas del lienzo principal (origen arriba-izquierda).
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default)]
    pub crop: Crop,
    /// Disposición en el lienzo vertical (`None` hasta que se activa).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical: Option<Layout>,
    #[serde(default, skip_serializing_if = "Effects::is_default")]
    pub effects: Effects,
}

fn one() -> f32 {
    1.0
}

/// Caja por defecto del mensaje del chat en un lienzo de `cw`×`ch`. En
/// horizontal, la mitad del ancho abajo a la izquierda (el mensaje crece hacia
/// arriba desde el borde inferior); en vertical, centrada (y el compositor
/// centra en ella la tarjeta).
fn chat_rect(cw: f32, ch: f32) -> Rect {
    if ch > cw {
        let (w, h) = ((cw * 0.9).round(), (ch * 0.4).round());
        (((cw - w) / 2.0).round(), ((ch - h) / 2.0).round(), w, h)
    } else {
        let (w, h) = ((cw * 0.5).round(), (ch * 0.42).round());
        ((cw * 0.03).round(), (ch - h - ch * 0.06).round(), w, h)
    }
}

/// Caja por defecto de la fuente «Chat»: en horizontal, una columna arriba a la
/// derecha (encima de donde se pone la cámara); en vertical, sobre la zona que
/// tapan los botones de cada plataforma.
fn chat_feed_rect(cw: f32, ch: f32) -> Rect {
    if ch > cw {
        ((cw * 0.05).round(), (ch * 0.5).round(), (cw * 0.72).round(), (ch * 0.28).round())
    } else {
        let w = (cw * 0.28).round();
        (cw - w - 32.0, 32.0, w, (ch * 0.6).round())
    }
}

/// Caja por defecto de la fuente «Alertas de Twitch»: arriba, centrada.
fn twitch_alerts_rect(cw: f32, ch: f32) -> Rect {
    let (w, h) = if ch > cw { ((cw * 0.9).round(), (ch * 0.2).round()) } else { ((cw * 0.42).round(), (ch * 0.3).round()) };
    (((cw - w) / 2.0).round(), (ch * 0.06).round(), w, h)
}

/// La caja que se le daba antes en cualquier lienzo: un tercio del ancho, abajo
/// a la izquierda.
fn old_chat_rect(cw: f32, ch: f32) -> Rect {
    let (w, h) = ((cw * 0.34).round(), (ch * 0.42).round());
    ((cw * 0.03).round(), (ch - h - ch * 0.06).round(), w, h)
}

fn yes() -> bool {
    true
}

/// Rectángulo (x, y, ancho, alto) en coordenadas de lienzo.
pub type Rect = (f32, f32, f32, f32);

/// Píxeles que siempre quedan visibles por eje, por mucho que se recorte.
pub const MIN_VISIBLE: f32 = 8.0;

/// Recorte en píxeles de la imagen original de la fuente (antes de escalarla).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Crop {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// "Contain": rectángulo y escala (lienzo / original) con que `content` cabe
/// centrado dentro de `rect` sin deformarse.
pub fn contain(rect: Rect, content: (f32, f32)) -> (Rect, f32) {
    let (x, y, w, h) = rect;
    let scale = (w / content.0.max(1.0)).min(h / content.1.max(1.0));
    let (cw, ch) = (content.0 * scale, content.1 * scale);
    ((x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch), scale)
}

/// Color 0xRRGGBB de "#RRGGBB", "RRGGBB" o "#RGB" (el `#` es opcional).
pub fn parse_hex_color(text: &str) -> Option<u32> {
    let hex = text.trim().trim_start_matches('#');
    // `from_str_radix` admite un signo delante: sólo dígitos hexadecimales.
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(value),
        3 => {
            let (r, g, b) = ((value >> 8) & 0xF, (value >> 4) & 0xF, value & 0xF);
            Some((r * 17) << 16 | (g * 17) << 8 | (b * 17))
        }
        _ => None,
    }
}

impl Crop {
    pub fn is_empty(&self) -> bool {
        *self == Crop::default()
    }

    /// Recorte válido para una imagen de tamaño `native`: valores enteros, no
    /// negativos y dejando al menos `MIN_VISIBLE` píxeles por eje.
    pub fn clamped(self, native: (f32, f32)) -> Self {
        let axis = |a: f32, b: f32, size: f32| {
            let room = (size - MIN_VISIBLE.min(size)).max(0.0);
            let a = a.round().clamp(0.0, room);
            (a, b.round().clamp(0.0, room - a))
        };
        let (left, right) = axis(self.left, self.right, native.0);
        let (top, bottom) = axis(self.top, self.bottom, native.1);
        Self { left, top, right, bottom }
    }

    /// Tamaño de la parte visible de una imagen de tamaño `native`.
    pub fn visible(&self, native: (f32, f32)) -> (f32, f32) {
        let c = self.clamped(native);
        (native.0 - c.left - c.right, native.1 - c.top - c.bottom)
    }

    /// Región visible normalizada (u0, v0, u1, v1) para muestrear la textura.
    pub fn uv(&self, native: (f32, f32)) -> [f32; 4] {
        let c = self.clamped(native);
        let (w, h) = (native.0.max(1.0), native.1.max(1.0));
        [c.left / w, c.top / h, 1.0 - c.right / w, 1.0 - c.bottom / h]
    }

    /// Caja que corresponde a pasar de este recorte a `to` sin cambiar la escala
    /// ni la posición en el lienzo de lo que ya se veía.
    pub fn recrop_rect(&self, to: Crop, rect: Rect, native: (f32, f32)) -> Rect {
        let from = self.clamped(native);
        let to = to.clamped(native);
        let ((x, y, _, _), scale) = contain(rect, from.visible(native));
        let (vw, vh) = to.visible(native);
        (
            (x + (to.left - from.left) * scale).round(),
            (y + (to.top - from.top) * scale).round(),
            (vw * scale).round().max(1.0),
            (vh * scale).round().max(1.0),
        )
    }
}

impl Source {
    /// Disposición en `canvas`. Sin disposición vertical propia se usa la principal.
    pub fn layout(&self, canvas: Canvas) -> Layout {
        let main = Layout { x: self.x, y: self.y, w: self.w, h: self.h, crop: self.crop, visible: self.visible };
        match canvas {
            Canvas::Main => main,
            Canvas::Vertical => self.vertical.unwrap_or(main),
        }
    }

    pub fn set_layout(&mut self, canvas: Canvas, layout: Layout) {
        match canvas {
            Canvas::Main => {
                (self.x, self.y, self.w, self.h) = (layout.x, layout.y, layout.w, layout.h);
                self.crop = layout.crop;
                self.visible = layout.visible;
            }
            Canvas::Vertical => self.vertical = Some(layout),
        }
    }

    pub fn set_geometry(&mut self, canvas: Canvas, rect: Rect, crop: Crop) -> bool {
        let mut layout = self.layout(canvas);
        if (layout.x, layout.y, layout.w, layout.h) == rect && layout.crop == crop {
            return false;
        }
        (layout.x, layout.y, layout.w, layout.h) = rect;
        layout.crop = crop;
        self.set_layout(canvas, layout);
        true
    }

    /// Copia de la fuente tal como está en `canvas`: los campos de posición,
    /// recorte y visibilidad pasan a ser los de ese lienzo.
    pub fn view(&self, canvas: Canvas) -> Source {
        let mut view = self.clone();
        if canvas != Canvas::Main {
            view.set_layout(Canvas::Main, self.layout(canvas));
        }
        view
    }

    /// Guarda una vista editada (ver [`Source::view`]) en la fuente.
    pub fn apply_view(&mut self, canvas: Canvas, view: Source) {
        match canvas {
            Canvas::Main => *self = view,
            Canvas::Vertical => {
                let main = self.layout(Canvas::Main);
                let layout = view.layout(Canvas::Main);
                *self = view;
                self.set_layout(Canvas::Main, main);
                self.vertical = Some(layout);
            }
        }
    }

    pub fn rect(&self) -> Rect {
        (self.x, self.y, self.w, self.h)
    }

    pub fn set_rect(&mut self, rect: Rect) {
        (self.x, self.y, self.w, self.h) = rect;
    }

    /// Aplica un recorte manteniendo en su sitio y a su escala lo que ya se veía.
    /// Pone al día la pantalla de una captura con las conectadas (`(id, uuid)`):
    /// con UUID, el id que tiene ahora; sin él (o con el nombre de GDI que se
    /// guardaba antes), el UUID de la que tiene su id. Devuelve si ha cambiado algo.
    pub fn sync_display(&mut self, displays: &[(u32, String)]) -> bool {
        let SourceKind::Display { display_id, uuid, .. } = &mut self.kind else { return false };
        let legacy = uuid.as_deref().is_some_and(legacy_display_uuid);
        if legacy {
            *uuid = None;
        }
        legacy | match uuid {
            Some(known) => match displays.iter().find(|(_, u)| u.eq_ignore_ascii_case(known)) {
                Some((id, _)) if id != display_id => {
                    *display_id = *id;
                    true
                }
                _ => false,
            },
            None => match displays.iter().find(|(id, u)| id == display_id && !u.is_empty()) {
                Some((_, u)) => {
                    *uuid = Some(u.clone());
                    true
                }
                None => false,
            },
        }
    }

    /// Sin tamaño original conocido sólo se guarda el recorte.
    pub fn set_crop(&mut self, crop: Crop, native: Option<(f32, f32)>) {
        match native {
            Some(native) => {
                let rect = self.crop.recrop_rect(crop, self.rect(), native);
                self.set_rect(rect);
                self.crop = crop.clamped(native);
            }
            None => {
                self.crop = Crop {
                    left: crop.left.round().max(0.0),
                    top: crop.top.round().max(0.0),
                    right: crop.right.round().max(0.0),
                    bottom: crop.bottom.round().max(0.0),
                };
            }
        }
    }

    pub fn new(name: impl Into<String>, kind: SourceKind, canvas: (u32, u32)) -> Self {
        let (cw, ch) = (canvas.0 as f32, canvas.1 as f32);
        let (x, y, w, h) = match &kind {
            SourceKind::Camera { .. } => {
                let w = (cw * 0.28).round();
                let h = (w * 9.0 / 16.0).round();
                (cw - w - 32.0, ch - h - 32.0, w, h)
            }
            SourceKind::Text { size, text, .. } => {
                (48.0, 48.0, (text.chars().count() as f32 * size * 0.6).max(64.0), size * 1.3)
            }
            SourceKind::Countdown(countdown) => {
                // Estimación; la UI la sustituye por la medida real del texto.
                let style = &countdown.style;
                let pad = if style.background { style.bg_padding.max(0.0) * 2.0 } else { 0.0 };
                let chars = countdown.layout_texts().iter().map(|t| t.chars().count()).max().unwrap_or(5);
                let (w, h) = ((chars as f32 * style.size * 0.62).max(64.0) + pad, style.size * 1.25 + pad);
                (((cw - w) / 2.0).round(), ((ch - h) / 2.0).round(), w.round(), h.round())
            }
            SourceKind::Chat(_) => chat_rect(cw, ch),
            SourceKind::ChatFeed(_) => chat_feed_rect(cw, ch),
            SourceKind::TwitchAlerts(_) => twitch_alerts_rect(cw, ch),
            _ => (0.0, 0.0, cw, ch),
        };
        Self {
            id: new_id(),
            name: name.into(),
            kind,
            visible: true,
            locked: false,
            x,
            y,
            w,
            h,
            opacity: 1.0,
            crop: Crop::default(),
            vertical: None,
            effects: Effects::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: u64,
    pub name: String,
    /// Orden de pintado: el primero queda al fondo.
    pub sources: Vec<Source>,
}

impl Scene {
    pub fn new(name: impl Into<String>) -> Self {
        Self { id: new_id(), name: name.into(), sources: Vec::new() }
    }

    /// Pone la fuente `id` en el sitio de `onto`: delante de ella si venía de
    /// detrás y detrás si venía de delante. Devuelve si se ha movido.
    pub fn move_source(&mut self, id: u64, onto: u64) -> bool {
        let find = |id| self.sources.iter().position(|s| s.id == id);
        let (Some(from), Some(to)) = (find(id), find(onto)) else { return false };
        if from == to {
            return false;
        }
        let source = self.sources.remove(from);
        self.sources.insert(to, source);
        true
    }

    /// La escena tal como se ve en `canvas` (ver [`Source::view`]).
    pub fn for_canvas(&self, canvas: Canvas) -> Scene {
        match canvas {
            Canvas::Main => self.clone(),
            Canvas::Vertical => Scene {
                id: self.id,
                name: self.name.clone(),
                sources: self.sources.iter().map(|s| s.view(canvas)).collect(),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub video: VideoSettings,
    /// Lienzo vertical simultáneo (TikTok, Instagram, Shorts).
    pub vertical: VerticalSettings,
    pub transition: TransitionSettings,
    pub output: OutputSettings,
    pub audio: AudioSettings,
    pub destinations: Vec<Destination>,
    pub scenes: Vec<Scene>,
    pub active_scene: u64,
    pub ui: UiSettings,
    /// Cuenta de Twitch conectada con «Conectar con Twitch».
    pub twitch: Option<TwitchAccount>,
    /// Canal de YouTube conectado con «Conectar con YouTube».
    pub youtube: Option<YouTubeAccount>,
    /// Cliente OAuth de Google con el que se inicia sesión en YouTube.
    pub youtube_client: YouTubeClient,
    /// Botones extra del ratón asignados en Ajustes → Ratón. Funcionan aunque
    /// la app esté en segundo plano (con el permiso de Accesibilidad).
    pub mouse_buttons: Vec<MouseBinding>,
    /// Atajos de teclado que funcionan con el juego en primer plano.
    pub hotkeys: Vec<Hotkey>,
    /// Guardar los últimos segundos con un atajo.
    pub replay: ReplaySettings,
    /// Cambiar de escena según la aplicación en primer plano.
    pub auto_scenes: AutoScenes,
    /// Con un juego a pantalla completa delante, la ventana deja de pintar el
    /// preview. La emisión y la grabación no cambian.
    pub game_mode: bool,
    /// Escena del modo pausa («Ahora vuelvo»).
    pub break_scene: Option<u64>,
    /// Canal de Twitch cuyo chat se lee sin iniciar sesión.
    pub twitch_chat_channel: String,
    /// Canal de Kick cuyo chat se lee (sin cuenta: Kick no la pide).
    pub kick_chat_channel: String,
    /// Client ID de una aplicación propia de Twitch, pegado en Ajustes.
    pub twitch_client_id: String,
    /// Los avisos de macOS no salen en las capturas de pantalla ni en el audio
    /// del sistema (Ajustes → General). Activado por defecto.
    pub hide_notifications: bool,
    /// Buscar versiones nuevas al abrir la app y cada pocas horas (Ajustes →
    /// General). Activado por defecto; sólo se instalan al pedirlo.
    pub check_updates: bool,
    /// Última versión de SignalFrame que abrió este perfil. Al abrirlo una más
    /// nueva, enseña las novedades de las que hay en medio.
    #[serde(default = "version_before_whats_new")]
    pub last_version: String,
}

/// Un perfil guardado sin `last_version` viene de una versión que todavía no
/// lo anotaba: la 0.4.0 o una anterior.
fn version_before_whats_new() -> String {
    "0.4.0".into()
}

/// Combinación de teclas de un atajo global.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyCombo {
    /// Código virtual de tecla de Windows.
    pub vk: u16,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

/// Un atajo de teclado global y lo que hace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub keys: KeyCombo,
    pub action: MouseAction,
}

/// Repetición instantánea: guarda en memoria lo último que se ha codificado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReplaySettings {
    /// Se pone en marcha sola al emitir o grabar.
    pub auto: bool,
    pub seconds: u32,
}

/// Duraciones que se ofrecen; se puede escribir cualquier otra de `REPLAY_RANGE`.
pub const REPLAY_SECONDS: [u32; 6] = [15, 30, 60, 120, 300, 600];
pub const REPLAY_RANGE: std::ops::RangeInclusive<u32> = 5..=900;

/// «45 s», «2 min», «1 min 30 s».
pub fn duration_label(seconds: u32) -> String {
    match (seconds / 60, seconds % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

/// Lee una duración escrita en segundos («90») o en minutos («1:30»).
/// `None` si no se entiende o se sale de `REPLAY_RANGE`.
pub fn parse_replay_seconds(text: &str) -> Option<u32> {
    let text = text.trim();
    let seconds = match text.split_once(':') {
        Some((m, s)) => {
            let s: u32 = s.parse().ok().filter(|s| *s < 60)?;
            m.parse::<u32>().ok()?.checked_mul(60)?.checked_add(s)?
        }
        None => text.parse().ok()?,
    };
    REPLAY_RANGE.contains(&seconds).then_some(seconds)
}

impl Default for ReplaySettings {
    fn default() -> Self {
        Self { auto: false, seconds: 30 }
    }
}

/// Reglas «al pasar a esta aplicación, esta escena».
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoScenes {
    pub enabled: bool,
    pub rules: Vec<AutoSceneRule>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoSceneRule {
    /// Nombre del proceso, sin `.exe`.
    pub app: String,
    pub scene: u64,
}

impl AutoScenes {
    /// Escena que toca con `app` en primer plano.
    pub fn scene_for(&self, app: &str) -> Option<u64> {
        self.rules.iter().find(|rule| rule.app.eq_ignore_ascii_case(app)).map(|rule| rule.scene).filter(|_| self.enabled)
    }
}

/// Un botón extra del ratón y lo que hace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseBinding {
    /// `buttonNumber` de macOS: 2 es la rueda, 3 y 4 los laterales.
    pub button: i64,
    pub action: MouseAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseAction {
    NextScene,
    PreviousScene,
    /// La escena que estaba en pantalla antes de la actual: pulsando otra vez, se alterna.
    LastScene,
    /// Una escena concreta, por su id.
    Scene(u64),
    ToggleMic,
    ToggleSystemAudio,
    /// Inicia o pausa las cuentas atrás de la escena activa.
    ToggleCountdowns,
    ClearChatHighlight,
    ToggleStream,
    ToggleRecord,
    /// Pausa la grabación o la reanuda en el mismo archivo.
    ToggleRecordPause,
    /// Guarda la repetición instantánea.
    SaveReplay,
    /// Entra o sale del modo pausa: escena de descanso y micro silenciado.
    ToggleBreak,
    /// Marcador en el directo de Twitch, para encontrar el momento después.
    StreamMarker,
    /// Un sonido del soundboard, por su id.
    PlaySound(u64),
    StopSounds,
    /// Mantener para hablar. Sólo en atajos de teclado.
    PushToTalk,
}

/// Cliente OAuth «App de escritorio» de Google Cloud, pegado en Ajustes → Emisión.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct YouTubeClient {
    pub id: String,
    #[serde(with = "secret")]
    pub secret: String,
}

/// Sesión de YouTube (OAuth de Google). Se guarda con permisos 600, como el resto.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct YouTubeAccount {
    pub channel_id: String,
    pub title: String,
    #[serde(with = "secret")]
    pub access_token: String,
    #[serde(with = "secret")]
    pub refresh_token: String,
}

/// Copia en una cuenta los tokens OAuth renovados. `false` si ya eran esos:
/// no hace falta volver a guardar la configuración.
fn replace_tokens(access_token: &mut String, refresh_token: &mut String, access: String, refresh: String) -> bool {
    if *access_token == access && *refresh_token == refresh {
        return false;
    }
    *access_token = access;
    *refresh_token = refresh;
    true
}

impl YouTubeAccount {
    /// Guarda los tokens renovados; `false` si no cambiaron.
    pub fn store_tokens(&mut self, access: String, refresh: String) -> bool {
        replace_tokens(&mut self.access_token, &mut self.refresh_token, access, refresh)
    }

    /// Página de YouTube Studio donde se prepara el directo de este canal.
    pub fn live_page(&self) -> Option<String> {
        let id = self.channel_id.trim();
        (!id.is_empty()).then(|| format!("https://studio.youtube.com/channel/{id}/livestreaming"))
    }
}

/// Sesión de Twitch (OAuth, flujo de código de dispositivo). Se guarda con el
/// resto de la configuración, que ya tiene permisos 600.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwitchAccount {
    pub user_id: String,
    pub login: String,
    pub display_name: String,
    #[serde(with = "secret")]
    pub access_token: String,
    #[serde(with = "secret")]
    pub refresh_token: String,
}

impl TwitchAccount {
    /// Guarda los tokens renovados; `false` si no cambiaron.
    pub fn store_tokens(&mut self, access: String, refresh: String) -> bool {
        replace_tokens(&mut self.access_token, &mut self.refresh_token, access, refresh)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatWindowSettings {
    /// Estaba abierta: se vuelve a abrir al arrancar.
    pub open: bool,
    /// Siempre por encima de las demás ventanas.
    pub on_top: bool,
    /// Pasos del 10 % de su letra, aparte de la del panel.
    pub zoom: i32,
    /// Dónde está y cuánto ocupa: x, y, ancho y alto.
    pub bounds: Option<[f32; 4]>,
}

/// Preferencias de la ventana que se recuerdan entre sesiones.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
    /// Anchos (px) de las columnas del panel inferior, de izquierda a derecha.
    /// Vacío: los anchos por defecto.
    pub dock_columns: Vec<f32>,
    /// Altura (px) del panel inferior, sin la barra de estado. 0: la de por defecto.
    pub dock_height: f32,
    /// Panel lateral de Twitch (chat e información del stream) visible.
    pub twitch_panel: bool,
    /// El chat va a la izquierda del preview (por defecto, a la derecha).
    pub chat_left: bool,
    /// Pasos del 10 % que se ha agrandado (o reducido) la letra del chat.
    pub chat_zoom: i32,
    /// El chat en su propia ventana.
    pub chat_window: ChatWindowSettings,
    /// Insignias de Twitch (suscriptor, moderador…) junto a cada mensaje del chat.
    pub twitch_badges: bool,
    /// Lienzos ocultos en el preview cuando hay lienzo vertical (siempre se ve alguno).
    pub hidden_canvases: Vec<Canvas>,
    /// Idioma de la interfaz.
    pub language: crate::i18n::Language,
}

impl Default for Config {
    fn default() -> Self {
        let scene = Scene::new(tr("Escena", "Scene"));
        let active_scene = scene.id;
        Self {
            video: VideoSettings::default(),
            vertical: VerticalSettings::default(),
            transition: TransitionSettings::default(),
            output: OutputSettings::default(),
            audio: AudioSettings::default(),
            destinations: Platform::ALL
                .iter()
                .filter(|p| **p != Platform::Custom)
                .map(|p| Destination::new(*p))
                .collect(),
            scenes: vec![scene],
            active_scene,
            ui: UiSettings::default(),
            twitch: None,
            youtube: None,
            youtube_client: YouTubeClient::default(),
            mouse_buttons: Vec::new(),
            hotkeys: Vec::new(),
            replay: ReplaySettings::default(),
            auto_scenes: AutoScenes::default(),
            game_mode: true,
            break_scene: None,
            twitch_chat_channel: String::new(),
            kick_chat_channel: String::new(),
            twitch_client_id: String::new(),
            hide_notifications: true,
            check_updates: true,
            // Un perfil nuevo no tiene novedades que contar.
            last_version: env!("CARGO_PKG_VERSION").into(),
        }
    }
}

/// Perfil de las pruebas (en vez de `SIGNALFRAME_CONFIG_DIR`: cambiar el entorno
/// con otros hilos en marcha no es seguro).
#[cfg(test)]
static TEST_DIR: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

#[cfg(test)]
thread_local! {
    /// Perfil de la prueba que corre en este hilo: las pruebas en paralelo no
    /// se pisan el archivo (el planificador de GPUI de los tests ejecuta las
    /// tareas en segundo plano en el mismo hilo).
    static THREAD_TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Las pruebas guardan la configuración en `dir` (en una carpeta propia de su
/// hilo), nunca en el perfil real.
#[cfg(test)]
pub fn use_test_dir(dir: PathBuf) {
    let thread = format!("{:?}", std::thread::current().id()).replace(|c: char| !c.is_ascii_alphanumeric(), "");
    THREAD_TEST_DIR.with(|d| *d.borrow_mut() = Some(dir.join(thread)));
    *TEST_DIR.write().unwrap_or_else(|e| e.into_inner()) = Some(dir);
}

impl Config {
    pub fn path() -> PathBuf {
        #[cfg(test)]
        if let Some(dir) = THREAD_TEST_DIR.with(|d| d.borrow().clone()) {
            return dir.join("config.json");
        }
        #[cfg(test)]
        if let Some(dir) = TEST_DIR.read().unwrap_or_else(|e| e.into_inner()).clone() {
            return dir.join("config.json");
        }
        // SIGNALFRAME_CONFIG_DIR permite perfiles alternativos (y pruebas sin tocar el real).
        if let Some(dir) = std::env::var_os("SIGNALFRAME_CONFIG_DIR") {
            return PathBuf::from(dir).join("config.json");
        }
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("SignalFrame").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        let mut cfg: Config = match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(cfg) => cfg,
                Err(e) => {
                    // Se arranca con la configuración por defecto, pero el primer
                    // guardado sobrescribiría escenas, destinos y claves: se aparta
                    // antes una copia del archivo que no se pudo leer.
                    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
                    let backup = path.with_extension(format!("json.unreadable-{stamp}"));
                    match std::fs::copy(&path, &backup) {
                        Ok(_) => log::error!("No se pudo leer {} ({e}); copia en {}", path.display(), backup.display()),
                        Err(copy) => log::error!("No se pudo leer {} ({e}) ni copiarlo: {copy}", path.display()),
                    }
                    Config::default()
                }
            },
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    log::error!("No se pudo abrir {}: {e}", path.display());
                }
                Config::default()
            }
        };
        cfg.normalize();
        cfg
    }

    /// Garantiza invariantes: al menos una escena, valores finitos y una escena activa válida.
    pub fn normalize(&mut self) {
        fn finite_clamp(v: f32, default: f32, min: f32, max: f32) -> f32 {
            if v.is_finite() { v.clamp(min, max) } else { default }
        }
        fn sanitize_layout(layout: &mut Layout) {
            layout.x = finite_clamp(layout.x, 0.0, -32768.0, 32768.0);
            layout.y = finite_clamp(layout.y, 0.0, -32768.0, 32768.0);
            layout.w = finite_clamp(layout.w, 64.0, 1.0, 32768.0);
            layout.h = finite_clamp(layout.h, 64.0, 1.0, 32768.0);
            let crop = &mut layout.crop;
            crop.left = finite_clamp(crop.left, 0.0, 0.0, 32768.0);
            crop.top = finite_clamp(crop.top, 0.0, 0.0, 32768.0);
            crop.right = finite_clamp(crop.right, 0.0, 0.0, 32768.0);
            crop.bottom = finite_clamp(crop.bottom, 0.0, 0.0, 32768.0);
        }
        if self.scenes.is_empty() {
            self.scenes.push(Scene::new(tr("Escena", "Scene")));
        }
        self.video.fps = self.video.fps.clamp(1, 120);
        self.video.width = self.video.width.clamp(160, 7680) & !1;
        self.video.height = self.video.height.clamp(90, 4320) & !1;
        self.vertical.width = self.vertical.width.clamp(160, 4320) & !1;
        self.vertical.height = self.vertical.height.clamp(160, 7680) & !1;
        self.vertical.bitrate_kbps = self.vertical.bitrate_kbps.clamp(200, 100_000);
        self.output.video_bitrate_kbps = self.output.video_bitrate_kbps.clamp(200, 150_000);
        self.output.keyframe_interval_sec = self.output.keyframe_interval_sec.clamp(1, 30);
        // 256 kbps (de la versión de macOS) pasa al máximo de Windows.
        if self.output.audio_bitrate_kbps > 192 {
            self.output.audio_bitrate_kbps = 192;
        }
        if !AUDIO_BITRATES.contains(&self.output.audio_bitrate_kbps) {
            self.output.audio_bitrate_kbps = 160;
        }
        self.audio.mic_volume = finite_clamp(self.audio.mic_volume, 1.0, 0.0, 2.0);
        self.audio.system_volume = finite_clamp(self.audio.system_volume, 1.0, 0.0, 2.0);
        self.audio.sanitize_filters();
        self.replay.seconds = self.replay.seconds.clamp(*REPLAY_RANGE.start(), *REPLAY_RANGE.end());
        self.ui.dock_height = if self.ui.dock_height.is_finite() && self.ui.dock_height > 0.0 {
            self.ui.dock_height.clamp(100.0, 2000.0)
        } else {
            0.0
        };
        for col in &mut self.ui.dock_columns {
            *col = finite_clamp(*col, 220.0, 80.0, 2000.0);
        }

        // Asegura que NEXT_ID supera cualquier id cargado antes de reparar duplicados.
        let initial_max = self
            .scenes
            .iter()
            .flat_map(|s| std::iter::once(s.id).chain(s.sources.iter().map(|x| x.id)))
            .chain(self.destinations.iter().map(|d| d.id))
            .chain(self.audio.extras.iter().map(|e| e.id))
            .max()
            .unwrap_or(0);
        new_id();
        NEXT_ID.fetch_max(initial_max.saturating_add(1), Ordering::Relaxed);

        // Cada plataforma tiene su destino principal, que no se puede borrar. Un
        // perfil guardado antes de que existiera una plataforma la recibe
        // desactivada, detrás de las demás y antes de los personalizados.
        for platform in Platform::ALL {
            if platform == Platform::Custom || self.destinations.iter().any(|d| d.platform == platform) {
                continue;
            }
            let at = self.destinations.iter().rposition(|d| d.platform != Platform::Custom).map_or(0, |ix| ix + 1);
            self.destinations.insert(at, Destination::new(platform));
        }

        // Destinos, escenas y fuentes comparten espacio de ids: uno nulo o repetido se renueva.
        let mut seen_ids = std::collections::HashSet::new();
        let mut unique = |id: &mut u64| {
            if *id == 0 || !seen_ids.insert(*id) {
                *id = new_id();
                seen_ids.insert(*id);
            }
        };
        for dest in &mut self.destinations {
            unique(&mut dest.id);
        }
        for extra in &mut self.audio.extras {
            unique(&mut extra.id);
        }
        let effects = Effects::default();
        for scene in &mut self.scenes {
            unique(&mut scene.id);
            for source in &mut scene.sources {
                unique(&mut source.id);
                let mut main = source.layout(Canvas::Main);
                sanitize_layout(&mut main);
                source.set_layout(Canvas::Main, main);
                source.opacity = finite_clamp(source.opacity, 1.0, 0.0, 1.0);
                if let Some(v) = &mut source.vertical {
                    sanitize_layout(v);
                }
                source.effects.radius = finite_clamp(source.effects.radius, effects.radius, 0.0, 8192.0);
                source.effects.border_width = finite_clamp(source.effects.border_width, effects.border_width, 0.0, 512.0);
                let fx = &mut source.effects;
                for value in [&mut fx.brightness, &mut fx.contrast, &mut fx.saturation] {
                    *value = finite_clamp(*value, 0.0, -1.0, 1.0);
                }
                if let Some(key) = &mut fx.chroma {
                    let default = ChromaKey::default();
                    key.similarity = finite_clamp(key.similarity, default.similarity, 0.0, 1.0);
                    key.smoothness = finite_clamp(key.smoothness, default.smoothness, 0.0, 1.0);
                    key.spill = finite_clamp(key.spill, default.spill, 0.0, 1.0);
                }
                match &mut source.kind {
                    SourceKind::Text { size, .. } => *size = finite_clamp(*size, 48.0, 4.0, 2000.0),
                    SourceKind::Chat(style) => {
                        let default = ChatOverlayStyle::default();
                        style.size = finite_clamp(style.size, default.size, 8.0, 500.0);
                        style.bg_opacity = finite_clamp(style.bg_opacity, default.bg_opacity, 0.0, 1.0);
                        style.bg_radius = finite_clamp(style.bg_radius, default.bg_radius, 0.0, 1000.0);
                        style.hide_secs = style.hide_secs.min(ChatOverlayStyle::MAX_HIDE_SECS);
                    }
                    SourceKind::ChatFeed(feed) => {
                        let default = ChatFeed::default();
                        feed.size = finite_clamp(feed.size, default.size, 8.0, 400.0);
                        feed.bg_opacity = finite_clamp(feed.bg_opacity, default.bg_opacity, 0.0, 1.0);
                        feed.bg_radius = finite_clamp(feed.bg_radius, default.bg_radius, 0.0, 1000.0);
                        feed.gap = finite_clamp(feed.gap, default.gap, 0.0, 500.0);
                    }
                    SourceKind::Browser(b) => {
                        b.width = b.width.clamp(1, 8192);
                        b.height = b.height.clamp(1, 8192);
                        b.fps = b.fps.clamp(1, 60);
                    }
                    SourceKind::TwitchAlerts(style) => {
                        let default = TwitchAlertStyle::default();
                        style.size = finite_clamp(style.size, default.size, 8.0, 400.0);
                        style.bg_opacity = finite_clamp(style.bg_opacity, default.bg_opacity, 0.0, 1.0);
                        let durations = TwitchAlertStyle::DURATION_SECS;
                        style.duration_secs = style.duration_secs.clamp(*durations.start(), *durations.end());
                    }
                    SourceKind::Countdown(c) => {
                        let default = CountdownStyle::default();
                        c.duration_secs = c.duration_secs.clamp(1, COUNTDOWN_MAX_SECS);
                        c.style.size = finite_clamp(c.style.size, default.size, 8.0, 2000.0);
                        c.style.bg_opacity = finite_clamp(c.style.bg_opacity, default.bg_opacity, 0.0, 1.0);
                        c.style.bg_radius = finite_clamp(c.style.bg_radius, default.bg_radius, 0.0, 2000.0);
                        c.style.bg_padding = finite_clamp(c.style.bg_padding, default.bg_padding, 0.0, 1000.0);
                    }
                    _ => {}
                }
            }
        }

        if !self.scenes.iter().any(|s| s.id == self.active_scene) {
            self.active_scene = self.scenes[0].id;
        }
        self.ensure_vertical_layouts();
        self.update_chat_defaults();
    }

    /// Guarda de forma atómica en la carpeta del usuario (`%APPDATA%`, que sólo
    /// puede leer él: contiene claves de emisión).
    pub fn save(&self) -> std::io::Result<()> {
        self.save_seq(next_save_seq())
    }

    /// Guarda sólo si ningún estado posterior (`seq` mayor) se ha guardado ya en la misma ruta.
    pub fn save_seq(&self, seq: u64) -> std::io::Result<()> {
        use std::io::Write;
        // Un guardado de fondo y el de salir pueden coincidir: con el mismo
        // temporal, uno truncaría el que el otro está a punto de renombrar, o un
        // clon antiguo en segundo plano pisaría uno más reciente.
        static SAVING: std::sync::LazyLock<parking_lot::Mutex<std::collections::BTreeMap<PathBuf, u64>>> =
            std::sync::LazyLock::new(|| parking_lot::Mutex::new(std::collections::BTreeMap::new()));
        let data = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        let path = Self::path();
        let mut latest = SAVING.lock();
        if latest.get(&path).is_some_and(|&done| seq < done) {
            return Ok(());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        file.write_all(&data)?;
        file.sync_all()?;
        std::fs::rename(&tmp, &path)?;
        latest.insert(path, seq);
        Ok(())
    }

    pub fn active_scene(&self) -> &Scene {
        self.scenes.iter().find(|s| s.id == self.active_scene).unwrap_or(&self.scenes[0])
    }

    pub fn active_scene_mut(&mut self) -> &mut Scene {
        let id = self.active_scene;
        let idx = self.scenes.iter().position(|s| s.id == id).unwrap_or(0);
        &mut self.scenes[idx]
    }

    /// Tamaño de un lienzo.
    pub fn canvas_size(&self, canvas: Canvas) -> (u32, u32) {
        match canvas {
            Canvas::Main => (self.video.width, self.video.height),
            Canvas::Vertical => (self.vertical.width, self.vertical.height),
        }
    }

    /// Lienzo que recibe un destino: con el vertical desactivado, todos el principal.
    /// Destino principal de una plataforma, al que se vincula su cuenta: el
    /// primero en horizontal o, si no hay, el primero.
    pub fn primary_destination(&self, platform: Platform) -> Option<&Destination> {
        let mut of_platform = self.destinations.iter().filter(|d| d.platform == platform);
        let first = of_platform.clone().next();
        of_platform.find(|d| d.canvas == Canvas::Main).or(first)
    }

    /// Añade, desactivada, una segunda señal de `platform` para el lienzo vertical.
    pub fn add_vertical_destination(&mut self, platform: Platform) -> Destination {
        let mut dest = Destination::new(platform);
        dest.name = format!("{} vertical", platform.label());
        dest.canvas = Canvas::Vertical;
        // Justo detrás de los de su plataforma, para que se vean juntos.
        let at = self.destinations.iter().rposition(|d| d.platform == platform).map_or(self.destinations.len(), |ix| ix + 1);
        self.destinations.insert(at, dest.clone());
        dest
    }

    pub fn dest_canvas(&self, dest: &Destination) -> Canvas {
        if self.vertical.enabled { dest.canvas } else { Canvas::Main }
    }

    /// Bitrate de vídeo de un lienzo.
    pub fn canvas_bitrate(&self, canvas: Canvas) -> u32 {
        match canvas {
            Canvas::Main => self.output.video_bitrate_kbps,
            Canvas::Vertical => self.vertical.bitrate_kbps,
        }
    }

    /// Bitrate con el que se emite un lienzo: el suyo, sin pasar del máximo de
    /// ninguno de sus destinos activos (todos reciben el mismo vídeo y Kick, por
    /// ejemplo, puede cortar la emisión si lo supera).
    pub fn stream_bitrate(&self, canvas: Canvas) -> u32 {
        self.destinations
            .iter()
            .filter(|d| d.enabled && d.is_configured() && !d.uses_enhanced(self) && self.dest_canvas(d) == canvas)
            .map(|d| d.platform.max_bitrate_kbps())
            .fold(self.canvas_bitrate(canvas), u32::min)
    }

    /// Con el lienzo vertical activo, da a cada fuente sin disposición vertical
    /// la del lienzo principal encajada en el vertical.
    /// Las fuentes del chat que siguen con el tamaño de letra y las cajas por
    /// defecto anteriores pasan a las actuales (ninguna de las dos cosas se
    /// distingue de una elección del usuario salvo por coincidir exactamente).
    fn update_chat_defaults(&mut self) {
        let sizes = Canvas::ALL.map(|canvas| {
            let (w, h) = self.canvas_size(canvas);
            (w as f32, h as f32)
        });
        for source in self.scenes.iter_mut().flat_map(|scene| scene.sources.iter_mut()) {
            let SourceKind::Chat(style) = &mut source.kind else { continue };
            // El nombre que se le ponía antes.
            if source.name == "Mensaje del chat" {
                source.name = tr("Chat individual", "Chat message").into();
            }
            if style.size == ChatOverlayStyle::OLD_SIZE {
                style.size = ChatOverlayStyle::SIZE;
            }
            for (canvas, (cw, ch)) in Canvas::ALL.into_iter().zip(sizes) {
                let layout = match canvas {
                    Canvas::Main => source.layout(canvas),
                    Canvas::Vertical => match source.vertical {
                        Some(layout) => layout,
                        None => continue,
                    },
                };
                if (layout.x, layout.y, layout.w, layout.h) == old_chat_rect(cw, ch) {
                    source.set_geometry(canvas, chat_rect(cw, ch), layout.crop);
                }
            }
        }
    }

    pub fn ensure_vertical_layouts(&mut self) {
        if self.vertical.enabled {
            self.fill_vertical_layouts();
        }
    }

    /// Da posición vertical a las fuentes que no la tengan, aunque el lienzo
    /// vertical esté apagado (para verlo sin activarlo).
    pub fn fill_vertical_layouts(&mut self) {
        let (main, vertical) = (self.canvas_size(Canvas::Main), self.canvas_size(Canvas::Vertical));
        for source in self.scenes.iter_mut().flat_map(|s| s.sources.iter_mut()) {
            if source.vertical.is_none() {
                source.vertical = Some(source.layout(Canvas::Main).mapped(main, vertical));
            }
        }
    }

    /// Memoria aproximada (bytes) que ocupa una repetición de `seconds`.
    pub fn replay_bytes(&self, seconds: u32) -> u64 {
        let kbps = self.output.video_bitrate_kbps + self.output.audio_bitrate_kbps;
        u64::from(kbps) * 1000 / 8 * u64::from(seconds)
    }

    /// Alguna escena tiene fuentes que sólo salen en Twitch.
    pub fn has_twitch_only_sources(&self) -> bool {
        self.scenes.iter().flat_map(|s| &s.sources).any(|s| s.kind.twitch_only())
    }

    /// Fuente nueva con su disposición por defecto en cada lienzo.
    pub fn new_source(&self, name: impl Into<String>, kind: SourceKind) -> Source {
        let mut source = Source::new(name, kind.clone(), self.canvas_size(Canvas::Main));
        if self.vertical.enabled {
            let vertical = Source::new("", kind, self.canvas_size(Canvas::Vertical));
            source.vertical = Some(vertical.layout(Canvas::Main));
        }
        source
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod canvas_tests;

#[cfg(test)]
mod countdown_tests;
