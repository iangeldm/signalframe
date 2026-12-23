//! Filtros de audio de cada entrada del mezclador y entradas adicionales
//! (aplicaciones sueltas y otros micrófonos).

use super::new_id;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};

/// Un filtro de la cadena. Se aplican en orden, antes del volumen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AudioFilter {
    Gain { db: f32 },
    HighPass { hz: f32 },
    LowPass { hz: f32 },
    /// Quita ruido de fondo con una red neuronal (RNNoise). `amount`: 0–100 %.
    NoiseSuppression { amount: f32 },
    /// Silencia por debajo de un umbral; se abre a `open_db` y se cierra a `close_db`.
    Gate { open_db: f32, close_db: f32, hold_ms: f32, release_ms: f32 },
    /// Baja poco a poco lo que queda por debajo del umbral (más natural que la puerta).
    Expander { threshold_db: f32, ratio: f32, release_ms: f32 },
    Equalizer { low_db: f32, mid_db: f32, high_db: f32 },
    Compressor { threshold_db: f32, ratio: f32, attack_ms: f32, release_ms: f32, makeup_db: f32 },
    /// Suaviza las eses.
    DeEsser { threshold_db: f32 },
    Limiter { ceiling_db: f32, release_ms: f32 },
    /// Retrasa la entrada para sincronizarla con el vídeo.
    Delay { ms: f32 },
    /// Suma los dos canales y los reparte por igual.
    Mono,
    InvertPolarity,
}

/// Un ajuste de un filtro, con lo que necesita la interfaz para pintarlo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterParam {
    pub label: &'static str,
    /// Qué cambia al moverlo (puede ir vacío si el nombre ya lo dice).
    pub hint: &'static str,
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
}

impl AudioFilter {
    /// Uno de cada tipo con sus valores de serie, en el orden en que se ofrecen.
    pub const DEFAULTS: [AudioFilter; 13] = [
        AudioFilter::NoiseSuppression { amount: 100.0 },
        AudioFilter::Gate { open_db: -38.0, close_db: -44.0, hold_ms: 200.0, release_ms: 150.0 },
        AudioFilter::Expander { threshold_db: -42.0, ratio: 3.0, release_ms: 120.0 },
        AudioFilter::HighPass { hz: 80.0 },
        AudioFilter::LowPass { hz: 14_000.0 },
        AudioFilter::Equalizer { low_db: 0.0, mid_db: 0.0, high_db: 0.0 },
        AudioFilter::DeEsser { threshold_db: -30.0 },
        AudioFilter::Compressor { threshold_db: -18.0, ratio: 3.0, attack_ms: 5.0, release_ms: 150.0, makeup_db: 3.0 },
        AudioFilter::Gain { db: 0.0 },
        AudioFilter::Limiter { ceiling_db: -3.0, release_ms: 60.0 },
        AudioFilter::Delay { ms: 0.0 },
        AudioFilter::Mono,
        AudioFilter::InvertPolarity,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Gain { .. } => tr("Ganancia", "Gain"),
            Self::HighPass { .. } => tr("Paso alto (quita graves)", "High-pass (low cut)"),
            Self::LowPass { .. } => tr("Paso bajo (quita agudos)", "Low-pass (high cut)"),
            Self::NoiseSuppression { .. } => tr("Supresión de ruido", "Noise suppression"),
            Self::Gate { .. } => tr("Puerta de ruido", "Noise gate"),
            Self::Expander { .. } => tr("Expansor", "Expander"),
            Self::Equalizer { .. } => tr("Ecualizador", "Equalizer"),
            Self::Compressor { .. } => tr("Compresor", "Compressor"),
            Self::DeEsser { .. } => tr("Suavizar eses", "De-esser"),
            Self::Limiter { .. } => tr("Limitador", "Limiter"),
            Self::Delay { .. } => tr("Retardo (sincronía)", "Delay (sync)"),
            Self::Mono => tr("Mono", "Mono"),
            Self::InvertPolarity => tr("Invertir polaridad", "Invert polarity"),
        }
    }

    /// Para qué sirve, en una frase.
    pub fn hint(&self) -> &'static str {
        match self {
            Self::Gain { .. } => tr("Sube o baja el volumen antes del resto de filtros.", "Raises or lowers the volume before the rest of the filters."),
            Self::HighPass { .. } => tr(
                "Quita los graves que no son voz: golpes de aire, pisadas y zumbidos.",
                "Removes the lows that aren't voice: plosives, footsteps and hum.",
            ),
            Self::LowPass { .. } => tr("Quita los agudos: siseos y chasquidos.", "Removes the highs: hiss and clicks."),
            Self::NoiseSuppression { .. } => tr(
                "Separa tu voz del ruido de fondo, como ventiladores o teclado, mientras hablas.",
                "Separates your voice from background noise, like fans or a keyboard, while you talk.",
            ),
            Self::Gate { .. } => tr(
                "Silencia la entrada cuando no hablas. Corta de golpe: el expansor es más natural.",
                "Mutes the input when you're not talking. It cuts abruptly: the expander sounds more natural.",
            ),
            Self::Expander { .. } => tr(
                "Baja poco a poco el ruido que queda entre frases.",
                "Gradually lowers the noise left between sentences.",
            ),
            Self::Equalizer { .. } => tr("Da cuerpo, claridad o brillo a la voz.", "Gives the voice body, clarity or brightness."),
            Self::Compressor { .. } => tr(
                "Iguala el volumen: los gritos no saturan y lo que dices bajito se oye.",
                "Evens out the volume: shouting doesn't clip and quiet words are heard.",
            ),
            Self::DeEsser { .. } => tr("Suaviza las eses que pinchan al oído.", "Softens harsh S sounds."),
            Self::Limiter { .. } => tr(
                "Un tope que el sonido nunca pasa. Va el último.",
                "A ceiling the sound never goes over. It goes last.",
            ),
            Self::Delay { .. } => tr(
                "Retrasa el sonido si se oye antes de que se vea.",
                "Delays the sound if it's heard before it's seen.",
            ),
            Self::Mono => tr(
                "Reparte el sonido por igual en los dos lados. Útil si sólo se oye por uno.",
                "Spreads the sound evenly across both sides. Useful if it's only heard on one.",
            ),
            Self::InvertPolarity => tr(
                "Da la vuelta a la onda. Prueba si dos micrófonos a la vez suenan huecos.",
                "Flips the wave. Try it if two microphones together sound hollow.",
            ),
        }
    }

    /// El mismo filtro con sus valores de serie.
    pub fn reset(&self) -> AudioFilter {
        let same = |f: &&AudioFilter| std::mem::discriminant(*f) == std::mem::discriminant(self);
        Self::DEFAULTS.iter().find(same).copied().unwrap_or(*self)
    }

    /// Ajustes del filtro: descripción y valor modificable.
    pub fn params_mut(&mut self) -> Vec<(FilterParam, &mut f32)> {
        fn p(label: &'static str, hint: &'static str, unit: &'static str, min: f32, max: f32, step: f32) -> FilterParam {
            FilterParam { label, hint, unit, min, max, step }
        }
        let threshold = tr("Umbral", "Threshold");
        let ratio_label = tr("Relación", "Ratio");
        let release = || {
            p(tr("Recuperación", "Release"), tr("Lo que tarda en volver a la normalidad", "How long it takes to go back to normal"), "ms", 5.0, 1_000.0, 5.0)
        };
        match self {
            Self::Gain { db } => vec![(p(tr("Ganancia", "Gain"), "", "dB", -30.0, 30.0, 0.5), db)],
            Self::HighPass { hz } => vec![(
                p(tr("Corte", "Cutoff"), tr("Quita lo más grave que este tono", "Removes anything lower than this pitch"), "Hz", 20.0, 400.0, 5.0),
                hz,
            )],
            Self::LowPass { hz } => vec![(
                p(tr("Corte", "Cutoff"), tr("Quita lo más agudo que este tono", "Removes anything higher than this pitch"), "Hz", 2_000.0, 20_000.0, 100.0),
                hz,
            )],
            Self::NoiseSuppression { amount } => vec![(
                p(
                    tr("Intensidad", "Amount"),
                    tr("Bájala si la voz suena metálica", "Lower it if your voice sounds metallic"),
                    "%",
                    0.0,
                    100.0,
                    5.0,
                ),
                amount,
            )],
            Self::Gate { open_db, close_db, hold_ms, release_ms } => vec![
                (p(tr("Se abre a", "Opens at"), tr("Más fuerte que esto, se oye", "Louder than this, it's heard"), "dB", -80.0, 0.0, 1.0), open_db),
                (p(tr("Se cierra a", "Closes at"), tr("Más flojo que esto, se silencia", "Quieter than this, it's muted"), "dB", -80.0, 0.0, 1.0), close_db),
                (p(tr("Espera", "Hold"), tr("Sigue abierta entre palabras", "Stays open between words"), "ms", 0.0, 1_000.0, 10.0), hold_ms),
                (release(), release_ms),
            ],
            Self::Expander { threshold_db, ratio, release_ms } => vec![
                (p(threshold, tr("Baja lo que suene más flojo que esto", "Lowers anything quieter than this"), "dB", -80.0, 0.0, 1.0), threshold_db),
                (p(ratio_label, tr("Cuánto lo baja", "How much it lowers it"), ":1", 1.0, 20.0, 0.5), ratio),
                (release(), release_ms),
            ],
            Self::Equalizer { low_db, mid_db, high_db } => vec![
                (p(tr("Graves", "Low"), tr("Cuerpo", "Body"), "dB", -20.0, 20.0, 0.5), low_db),
                (p(tr("Medios", "Mid"), tr("Presencia", "Presence"), "dB", -20.0, 20.0, 0.5), mid_db),
                (p(tr("Agudos", "High"), tr("Brillo", "Brightness"), "dB", -20.0, 20.0, 0.5), high_db),
            ],
            Self::Compressor { threshold_db, ratio, attack_ms, release_ms, makeup_db } => vec![
                (p(threshold, tr("Actúa sobre lo que suene más fuerte que esto", "Acts on anything louder than this"), "dB", -60.0, 0.0, 1.0), threshold_db),
                (p(ratio_label, tr("Cuánto lo baja", "How much it lowers it"), ":1", 1.0, 32.0, 0.5), ratio),
                (p(tr("Ataque", "Attack"), tr("Lo que tarda en actuar", "How long it takes to act"), "ms", 1.0, 200.0, 1.0), attack_ms),
                (release(), release_ms),
                (p(tr("Compensación", "Makeup"), tr("Recupera el volumen perdido", "Brings back the lost volume"), "dB", -12.0, 24.0, 0.5), makeup_db),
            ],
            Self::DeEsser { threshold_db } => vec![(
                p(threshold, tr("Cuanto más bajo, más suaviza", "The lower, the more it softens"), "dB", -60.0, 0.0, 1.0),
                threshold_db,
            )],
            Self::Limiter { ceiling_db, release_ms } => vec![
                (p(tr("Techo", "Ceiling"), tr("Nada suena más fuerte que esto", "Nothing gets louder than this"), "dB", -30.0, 0.0, 0.5), ceiling_db),
                (release(), release_ms),
            ],
            Self::Delay { ms } => vec![(p(tr("Retardo", "Delay"), "", "ms", 0.0, 2_000.0, 10.0), ms)],
            Self::Mono | Self::InvertPolarity => Vec::new(),
        }
    }

    /// Ajustes del filtro con su valor actual.
    pub fn params(mut self) -> Vec<(FilterParam, f32)> {
        self.params_mut().into_iter().map(|(param, value)| (param, *value)).collect()
    }

    /// Deja cada ajuste finito y dentro de su intervalo.
    fn sanitize(&mut self) {
        for (param, value) in self.params_mut() {
            *value = if value.is_finite() { value.clamp(param.min, param.max) } else { param.min.max(0.0f32.min(param.max)) };
        }
        if let Self::Gate { open_db, close_db, .. } = self {
            // Cerrarse por encima de donde se abre haría vibrar la puerta.
            *close_db = close_db.min(*open_db);
        }
    }
}

/// Un filtro de la lista, activado o no.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilterSlot {
    #[serde(default = "super::yes")]
    pub enabled: bool,
    pub filter: AudioFilter,
}

impl From<AudioFilter> for FilterSlot {
    fn from(filter: AudioFilter) -> Self {
        Self { enabled: true, filter }
    }
}

/// Cadenas ya preparadas para no tener que montarlas a mano.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterPreset {
    /// Voz limpia en una habitación normal.
    Voice,
    /// Teclado mecánico, ventiladores del PC, calle.
    NoisyRoom,
    /// Voz de radio: cálida y muy uniforme.
    Broadcast,
}

impl FilterPreset {
    pub const ALL: [FilterPreset; 3] = [FilterPreset::Voice, FilterPreset::NoisyRoom, FilterPreset::Broadcast];

    pub fn label(self) -> &'static str {
        match self {
            Self::Voice => tr("Voz clara", "Clear voice"),
            Self::NoisyRoom => tr("Habitación ruidosa", "Noisy room"),
            Self::Broadcast => tr("Voz de radio", "Broadcast voice"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Voice => tr("Limpia y nivelada, para una habitación normal.", "Clean and even, for a normal room."),
            Self::NoisyRoom => tr("Quita teclado, ventiladores y calle.", "Removes keyboard, fans and street noise."),
            Self::Broadcast => tr("Cálida, cercana y muy uniforme.", "Warm, close and very even."),
        }
    }

    pub fn filters(self) -> Vec<FilterSlot> {
        use AudioFilter::*;
        let chain: &[AudioFilter] = match self {
            Self::Voice => &[
                HighPass { hz: 80.0 },
                NoiseSuppression { amount: 70.0 },
                Compressor { threshold_db: -20.0, ratio: 3.0, attack_ms: 5.0, release_ms: 150.0, makeup_db: 4.0 },
                Limiter { ceiling_db: -3.0, release_ms: 60.0 },
            ],
            Self::NoisyRoom => &[
                HighPass { hz: 100.0 },
                NoiseSuppression { amount: 100.0 },
                Expander { threshold_db: -45.0, ratio: 4.0, release_ms: 150.0 },
                Compressor { threshold_db: -20.0, ratio: 3.0, attack_ms: 5.0, release_ms: 150.0, makeup_db: 4.0 },
                Limiter { ceiling_db: -3.0, release_ms: 60.0 },
            ],
            Self::Broadcast => &[
                HighPass { hz: 80.0 },
                NoiseSuppression { amount: 80.0 },
                Equalizer { low_db: 3.0, mid_db: -2.0, high_db: 2.5 },
                DeEsser { threshold_db: -30.0 },
                Compressor { threshold_db: -26.0, ratio: 4.0, attack_ms: 4.0, release_ms: 180.0, makeup_db: 7.0 },
                Limiter { ceiling_db: -3.0, release_ms: 60.0 },
            ],
        };
        chain.iter().copied().map(FilterSlot::from).collect()
    }
}

/// De dónde sale una entrada de audio adicional.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ExtraAudioKind {
    /// Lo que suena en una aplicación, por el nombre de su proceso (sin `.exe`).
    App { process: String },
    /// Otro micrófono o entrada de línea.
    Device { device: String },
}

/// Entrada de audio adicional del mezclador.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtraAudio {
    #[serde(default)]
    pub id: u64,
    pub name: String,
    pub kind: ExtraAudioKind,
    #[serde(default = "full")]
    pub volume: f32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub filters: Vec<FilterSlot>,
}

fn full() -> f32 {
    1.0
}

impl ExtraAudio {
    pub fn new(name: impl Into<String>, kind: ExtraAudioKind) -> Self {
        Self { id: new_id(), name: name.into(), kind, volume: 1.0, muted: false, filters: Vec::new() }
    }
}

/// Sonido del soundboard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    #[serde(default)]
    pub id: u64,
    pub name: String,
    pub path: String,
    #[serde(default = "full")]
    pub volume: f32,
}

impl Sound {
    /// Formatos que decodifica Windows sin instalar nada.
    pub const EXTENSIONS: [&str; 6] = ["mp3", "wav", "m4a", "aac", "flac", "wma"];

    /// Se llama como el archivo.
    pub fn new(path: &std::path::Path) -> Self {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        Self { id: new_id(), name, path: path.to_string_lossy().into_owned(), volume: 1.0 }
    }

    pub fn supported(path: &std::path::Path) -> bool {
        path.extension().is_some_and(|ext| Self::EXTENSIONS.iter().any(|e| ext.eq_ignore_ascii_case(e)))
    }
}

/// Baja el sonido del juego y de las aplicaciones mientras se habla.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ducking {
    pub enabled: bool,
    /// Cuánto baja (dB, positivo).
    pub amount_db: f32,
    /// Nivel de voz a partir del cual actúa.
    pub threshold_db: f32,
}

impl Default for Ducking {
    fn default() -> Self {
        Self { enabled: false, amount_db: 9.0, threshold_db: -35.0 }
    }
}

impl super::AudioSettings {
    pub(super) fn sanitize_filters(&mut self) {
        let extras = self.extras.iter_mut().map(|e| &mut e.filters);
        for slot in [&mut self.mic_filters, &mut self.system_filters].into_iter().chain(extras).flatten() {
            slot.filter.sanitize();
        }
        for extra in &mut self.extras {
            extra.volume = if extra.volume.is_finite() { extra.volume.clamp(0.0, 2.0) } else { 1.0 };
        }
        for sound in &mut self.sounds {
            sound.volume = if sound.volume.is_finite() { sound.volume.clamp(0.0, 1.5) } else { 1.0 };
        }
        let default = Ducking::default();
        let clamp = |v: f32, default: f32, min: f32, max: f32| if v.is_finite() { v.clamp(min, max) } else { default };
        self.ducking.amount_db = clamp(self.ducking.amount_db, default.amount_db, 1.0, 40.0);
        self.ducking.threshold_db = clamp(self.ducking.threshold_db, default.threshold_db, -70.0, 0.0);
    }

    /// Filtros de una entrada: el micro, el sistema o una adicional.
    pub fn filters_mut(&mut self, input: AudioInputId) -> Option<&mut Vec<FilterSlot>> {
        match input {
            AudioInputId::Mic => Some(&mut self.mic_filters),
            AudioInputId::System => Some(&mut self.system_filters),
            AudioInputId::Extra(id) => self.extras.iter_mut().find(|e| e.id == id).map(|e| &mut e.filters),
        }
    }

    pub fn filters(&self, input: AudioInputId) -> &[FilterSlot] {
        match input {
            AudioInputId::Mic => &self.mic_filters,
            AudioInputId::System => &self.system_filters,
            AudioInputId::Extra(id) => self.extras.iter().find(|e| e.id == id).map_or(&[], |e| &e.filters),
        }
    }
}

/// Una entrada del mezclador.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioInputId {
    Mic,
    System,
    Extra(u64),
}

#[cfg(test)]
mod tests {
    use super::super::{AudioSettings, Config};
    use super::*;

    #[test]
    fn every_filter_explains_itself_and_can_be_reset() {
        for filter in AudioFilter::DEFAULTS {
            assert!(!filter.hint().is_empty());
            assert_eq!(filter.reset(), filter);
            let mut moved = filter;
            for (param, value) in moved.params_mut() {
                *value = param.max;
            }
            assert_eq!(moved.reset(), filter);
        }
    }

    #[test]
    fn filters_survive_saving_and_bad_values_are_repaired() {
        let mut config = Config::default();
        config.audio.mic_filters = AudioFilter::DEFAULTS.map(FilterSlot::from).to_vec();
        config.audio.mic_filters.push(AudioFilter::Gain { db: f32::NAN }.into());
        config.audio.mic_filters.push(
            AudioFilter::Gate { open_db: -50.0, close_db: -20.0, hold_ms: 1.0, release_ms: 1e9 }.into(),
        );
        config.normalize();
        let gate = config.audio.mic_filters.last().unwrap().filter;
        assert_eq!(gate, AudioFilter::Gate { open_db: -50.0, close_db: -50.0, hold_ms: 1.0, release_ms: 1_000.0 });
        for slot in &config.audio.mic_filters {
            for (param, value) in slot.filter.params() {
                assert!((param.min..=param.max).contains(&value), "{} = {value}", param.label);
            }
        }
        let json = serde_json::to_string(&config.audio).unwrap();
        assert_eq!(serde_json::from_str::<AudioSettings>(&json).unwrap(), config.audio);
    }

    #[test]
    fn a_profile_without_filters_keeps_the_quick_voice_processing() {
        let audio: AudioSettings = serde_json::from_str(r#"{"mic_enabled":true,"voice_processing":true}"#).unwrap();
        assert!(audio.voice_processing && audio.mic_filters.is_empty() && audio.extras.is_empty());
        assert!(!audio.ducking.enabled);
    }
}
