//! Codificador H.264/HEVC de Media Foundation detrás de `encoder::CompressionSession`.
//!
//! Un hilo propio es dueño del MFT: recibe órdenes por un canal y, con los
//! codificadores por hardware (asíncronos), atiende sus eventos `NeedInput` y
//! `HaveOutput`. Los frames entran como texturas D3D11 (sin copias) si el MFT
//! acepta el gestor DXGI; si no, se copian a memoria.

use crate::props::{PropBool, Retained, Prop, Value};
use crate::media::{SampleBuffer, MediaTime, SampleData};
use crate::keys::*;
use crate::buffer::PixelBuffer;
use crate::encoder::{ENCODER_MALFUNCTION, INVALID_SESSION, CODEC_HEVC};
use parking_lot::Mutex;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{GUID, Interface};

/// El MFT de NVIDIA no soporta que un codificador se cree o configure mientras
/// otro se cierra: se cae dentro de `nvEncMFTH264x`. Activar, configurar y cerrar
/// van de uno en uno (codificar, no).
static LIFECYCLE: Mutex<()> = Mutex::new(());

type Output = Box<dyn Fn(Result<&SampleBuffer, i32>) + Send + Sync>;

enum Command {
    Prepare(Sender<i32>),
    /// Cambió una propiedad: se vuelven a leer todas de `props`.
    Set,
    Frame { frame: PixelBuffer, pts: MediaTime, duration: MediaTime, key: bool, warm: bool },
    Flush(Sender<i32>),
}

/// `SIGNALFRAME_DEBUG_ENCODER`: traza el codificador en stderr.
fn debug() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("SIGNALFRAME_DEBUG_ENCODER").is_some());
    *ON
}

pub(crate) struct Encoder {
    commands: Mutex<Option<Sender<Command>>>,
    props: Arc<Mutex<HashMap<&'static str, Value>>>,
    prepared: AtomicBool,
    invalid: Arc<AtomicBool>,
    hardware: bool,
}

const H264_PROFILE_BASE: u32 = 66;
const H264_PROFILE_MAIN: u32 = 77;
const H264_PROFILE_HIGH: u32 = 100;

struct Config {
    width: u32,
    height: u32,
    hevc: bool,
}

/// MFT activado con lo que se sabe de él.
struct Mft {
    transform: IMFTransform,
    hardware: bool,
    asynchronous: bool,
    d3d: bool,
}

fn enum_encoders(hevc: bool, hardware: bool) -> Vec<IMFActivate> {
    let input = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 };
    let output = MFT_REGISTER_TYPE_INFO {
        guidMajorType: MFMediaType_Video,
        guidSubtype: if hevc { MFVideoFormat_HEVC } else { MFVideoFormat_H264 },
    };
    let flags = if hardware {
        MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER
    } else {
        MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_ASYNCMFT | MFT_ENUM_FLAG_SORTANDFILTER
    };
    let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    // SAFETY: tipos locales; el array lo reserva Media Foundation y se libera
    // con CoTaskMemFree tras tomar cada elemento.
    unsafe {
        if MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, flags, Some(&input), Some(&output), &mut list, &mut count).is_err()
            || list.is_null()
        {
            return Vec::new();
        }
        let out = (0..count as usize).filter_map(|i| (*list.add(i)).take()).collect();
        CoTaskMemFree(Some(list as *const _));
        out
    }
}

/// Codificadores por hardware disponibles (nombre de cada uno).
pub fn hardware_encoders(hevc: bool) -> Vec<String> {
    if !crate::com::media_foundation() {
        return Vec::new();
    }
    enum_encoders(hevc, true)
        .iter()
        .filter_map(|a| {
            let mut value = windows::core::PWSTR::null();
            let mut len = 0u32;
            // SAFETY: activador válido; la cadena se libera tras copiarla.
            unsafe {
                a.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut value, &mut len).ok()?;
                let text = value.to_string().ok();
                CoTaskMemFree(Some(value.0 as *const _));
                text
            }
        })
        .collect()
}

fn activate(hevc: bool, hardware: Option<bool>) -> Option<Mft> {
    let mut candidates = Vec::new();
    if hardware != Some(false) {
        candidates.extend(enum_encoders(hevc, true).into_iter().map(|a| (a, true)));
    }
    if hardware != Some(true) {
        candidates.extend(enum_encoders(hevc, false).into_iter().map(|a| (a, false)));
    }
    for (activate, hw) in candidates {
        // SAFETY: activador válido; los atributos del MFT se leen y escriben
        // sobre el objeto recién activado.
        unsafe {
            let Ok(transform) = activate.ActivateObject::<IMFTransform>() else { continue };
            let attrs = transform.GetAttributes().ok();
            let asynchronous = attrs.as_ref().and_then(|a| a.GetUINT32(&MF_TRANSFORM_ASYNC).ok()).unwrap_or(0) == 1;
            if asynchronous && let Some(a) = &attrs {
                let _ = a.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1);
            }
            let d3d = attrs.as_ref().and_then(|a| a.GetUINT32(&MF_SA_D3D11_AWARE).ok()).unwrap_or(0) == 1;
            if let Some(a) = &attrs {
                let _ = a.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            return Some(Mft { transform, hardware: hw, asynchronous, d3d });
        }
    }
    None
}

fn pack(high: u32, low: u32) -> u64 {
    ((high as u64) << 32) | low as u64
}

fn int(props: &HashMap<&'static str, Value>, key: &PropKey) -> Option<i64> {
    match props.get(key.as_str())? {
        Value::Int(v) => Some(*v),
        Value::Float(v) => Some(*v as i64),
        _ => None,
    }
}

fn float(props: &HashMap<&'static str, Value>, key: &PropKey) -> Option<f64> {
    match props.get(key.as_str())? {
        Value::Int(v) => Some(*v as f64),
        Value::Float(v) => Some(*v),
        _ => None,
    }
}

fn flag(props: &HashMap<&'static str, Value>, key: &PropKey) -> Option<bool> {
    match props.get(key.as_str())? {
        Value::Bool(v) => Some(*v),
        _ => None,
    }
}

fn text(props: &HashMap<&'static str, Value>, key: &PropKey) -> Option<&'static str> {
    match props.get(key.as_str())? {
        Value::Text(v) => Some(v),
        _ => None,
    }
}

use crate::props::PropKey;

fn codec_set(api: &ICodecAPI, key: &GUID, value: u32) -> bool {
    // SAFETY: interfaz válida y VARIANT local de tipo UI4.
    unsafe { api.SetValue(key, &VARIANT::from(value)).is_ok() }
}

/// Bitrates y modo de control según las propiedades (como VideoToolbox).
fn apply_rate(api: &ICodecAPI, props: &HashMap<&'static str, Value>) -> i32 {
    if let Some(q) = float(props, key_quality()) {
        let ok = codec_set(api, &CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_Quality.0 as u32)
            && codec_set(api, &CODECAPI_AVEncCommonQuality, (q.clamp(0.0, 1.0) * 100.0).round() as u32);
        return if ok { 0 } else { ENCODER_MALFUNCTION };
    }
    if let Some(bps) = int(props, key_constant_bit_rate()) {
        let ok = codec_set(api, &CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_CBR.0 as u32)
            && codec_set(api, &CODECAPI_AVEncCommonMeanBitRate, bps.clamp(1, u32::MAX as i64) as u32);
        return if ok { 0 } else { ENCODER_MALFUNCTION };
    }
    if let Some(bps) = int(props, key_average_bit_rate()) {
        let peak = match props.get(key_data_rate_limits().as_str()) {
            Some(Value::Array(limits)) => match limits.as_slice() {
                [Value::Int(bytes), Value::Float(secs)] if *secs > 0.0 => Some((*bytes as f64 * 8.0 / secs) as i64),
                [Value::Int(bytes), Value::Int(secs)] if *secs > 0 => Some(*bytes * 8 / secs),
                _ => None,
            },
            _ => None,
        };
        let mode = if peak.is_some() { eAVEncCommonRateControlMode_PeakConstrainedVBR } else { eAVEncCommonRateControlMode_UnconstrainedVBR };
        let mut ok = codec_set(api, &CODECAPI_AVEncCommonRateControlMode, mode.0 as u32)
            && codec_set(api, &CODECAPI_AVEncCommonMeanBitRate, bps.clamp(1, u32::MAX as i64) as u32);
        if let Some(peak) = peak {
            ok &= codec_set(api, &CODECAPI_AVEncCommonMaxBitRate, peak.clamp(1, u32::MAX as i64) as u32);
        }
        return if ok { 0 } else { ENCODER_MALFUNCTION };
    }
    0
}

impl Encoder {
    pub(crate) fn new(
        width: i32,
        height: i32,
        codec: u32,
        spec: Option<&crate::props::PropDict>,
        source: Option<(u32, u32, u32)>,
        output: Output,
    ) -> Result<Self, i32> {
        if width < 16 || height < 16 || width > 8192 || height > 8192 {
            return Err(-12902);
        }
        let hardware = spec.and_then(|s| {
            if s.bool(spec_require_hardware_accelerated_video_encoder()) == Some(true) {
                Some(true)
            } else if s.bool(spec_enable_hardware_accelerated_video_encoder()) == Some(false) {
                Some(false)
            } else {
                None
            }
        });
        let config = Config { width: width as u32 & !1, height: height as u32 & !1, hevc: codec == CODEC_HEVC };
        let _ = source;
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let props = Arc::new(Mutex::new(HashMap::new()));
        let invalid = Arc::new(AtomicBool::new(false));
        let (thread_props, thread_invalid) = (props.clone(), invalid.clone());
        crate::process::spawn_detached("signalframe-encoder", move || {
            crate::process::set_thread_qos(crate::process::ThreadQos::UserInteractive);
            if !crate::com::media_foundation() {
                let _ = ready_tx.send(Err(-12902));
                return;
            }
            let activated = {
                let _lifecycle = LIFECYCLE.lock();
                activate(config.hevc, hardware)
            };
            let Some(mft) = activated else {
                let _ = ready_tx.send(Err(-12908));
                return;
            };
            if debug() {
                eprintln!("[mf] codificador hardware={} asíncrono={} d3d={}", mft.hardware, mft.asynchronous, mft.d3d);
            }
            let _ = ready_tx.send(Ok(mft.hardware));
            let mut worker = Worker {
                mft,
                config,
                props: thread_props,
                output,
                invalid: thread_invalid,
                api: None,
                pending: VecDeque::new(),
                warm: Vec::new(),
                manager: None,
                started: false,
                param_sets: Vec::new(),
                rx,
                queued: VecDeque::new(),
                scaler: None,
                scaled: None,
                need_input: 0,
                drained: false,
            };
            worker.run();
            let _lifecycle = LIFECYCLE.lock();
            worker.shutdown();
            drop(worker);
        });
        let hardware = ready_rx.recv().map_err(|_| -12902)??;
        Ok(Self { commands: Mutex::new(Some(tx)), props, prepared: AtomicBool::new(false), invalid, hardware })
    }

    fn send(&self, command: Command) -> bool {
        self.commands.lock().as_ref().is_some_and(|tx| tx.send(command).is_ok())
    }

    pub(crate) fn set(&self, key: &'static str, value: Value) -> i32 {
        if self.invalid.load(Ordering::Acquire) {
            return INVALID_SESSION;
        }
        self.props.lock().insert(key, value);
        if self.prepared.load(Ordering::Acquire) {
            self.send(Command::Set);
        }
        0
    }

    pub(crate) fn get(&self, key: &'static str) -> Option<Retained<Prop>> {
        if key == key_using_hardware_accelerated_video_encoder().as_str() {
            return Some(Prop::retained(PropBool::new(self.hardware).value().clone()));
        }
        None
    }

    pub(crate) fn prepare(&self) -> i32 {
        let (tx, rx) = channel();
        if !self.send(Command::Prepare(tx)) {
            return INVALID_SESSION;
        }
        let status = rx.recv().unwrap_or(INVALID_SESSION);
        if status == 0 {
            self.prepared.store(true, Ordering::Release);
        }
        status
    }

    pub(crate) fn encode(&self, frame: &PixelBuffer, pts: MediaTime, duration: MediaTime, key: bool, warm: bool) -> i32 {
        if self.invalid.load(Ordering::Acquire) {
            return INVALID_SESSION;
        }
        if !self.prepared.load(Ordering::Acquire) && self.prepare() != 0 {
            return ENCODER_MALFUNCTION;
        }
        if self.send(Command::Frame { frame: frame.clone(), pts, duration, key, warm }) { 0 } else { INVALID_SESSION }
    }

    pub(crate) fn flush(&self) -> i32 {
        let (tx, rx) = channel();
        if !self.send(Command::Flush(tx)) {
            return INVALID_SESSION;
        }
        rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap_or(ENCODER_MALFUNCTION)
    }

    pub(crate) fn invalidate(&self) {
        // Lo ya enviado suele estar codificado (como en VideoToolbox): se recoge lo que salga enseguida.
        if !self.invalid.load(Ordering::Acquire) {
            let (tx, rx) = channel();
            if self.send(Command::Flush(tx)) {
                let _ = rx.recv_timeout(std::time::Duration::from_millis(300));
            }
        }
        self.invalid.store(true, Ordering::Release);
        self.commands.lock().take();
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        if !self.invalid.load(Ordering::Acquire) {
            let _ = self.flush();
        }
        self.commands.lock().take();
    }
}

struct Worker {
    mft: Mft,
    config: Config,
    props: Arc<Mutex<HashMap<&'static str, Value>>>,
    output: Output,
    invalid: Arc<AtomicBool>,
    api: Option<ICodecAPI>,
    /// Frames enviados al codificador que aún puede estar leyendo.
    pending: VecDeque<PixelBuffer>,
    /// PTS (100 ns) de los frames de precalentamiento: su salida se descarta.
    warm: Vec<i64>,
    manager: Option<IMFDXGIDeviceManager>,
    started: bool,
    /// SPS/PPS (y VPS) del último keyframe, para el átomo de configuración.
    param_sets: Vec<Vec<u8>>,
    rx: Receiver<Command>,
    /// Frames que esperan a que el MFT asíncrono los pida.
    queued: VecDeque<(PixelBuffer, MediaTime, MediaTime, bool, bool)>,
    /// Frames de otro tamaño: se escalan en la GPU al de la sesión.
    scaler: Option<crate::gfx::Scaler>,
    scaled: Option<crate::buffer::BufferPool>,
    /// Peticiones de entrada (`NeedInput`) sin atender.
    need_input: u32,
    drained: bool,
}

impl Worker {
    fn fail(&self, status: i32) {
        self.invalid.store(true, Ordering::Release);
        (self.output)(Err(status));
    }

    fn run(&mut self) {
        loop {
            if self.mft.asynchronous && self.started {
                if !self.async_step() {
                    break;
                }
                continue;
            }
            let Ok(command) = self.rx.recv() else { break };
            if !self.handle(command) {
                break;
            }
        }
    }

    /// Cierra el MFT antes de soltarlo.
    fn shutdown(&mut self) {
        if self.started {
            // SAFETY: MFT propio; descarta lo pendiente y avisa del final del streaming.
            unsafe {
                let _ = self.mft.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
                let _ = self.mft.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
                let _ = self.mft.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
            }
        }
        if let Ok(shutdown) = self.mft.transform.cast::<IMFShutdown>() {
            // SAFETY: MFT propio que ya no se usa.
            unsafe {
                let _ = shutdown.Shutdown();
            }
        }
    }

    /// Atiende una orden (en un MFT asíncrono los frames esperan en `queued`
    /// a que el codificador los pida).
    fn handle(&mut self, command: Command) -> bool {
        match command {
            Command::Prepare(reply) => {
                let status = self.configure();
                let _ = reply.send(status);
            }
            Command::Set => {
                let props = self.props.lock().clone();
                if let Some(api) = &self.api {
                    apply_rate(api, &props);
                }
            }
            Command::Frame { frame, pts, duration, key, warm } => {
                if !self.started && self.configure() != 0 {
                    return true;
                }
                if self.mft.asynchronous {
                    self.queued.push_back((frame, pts, duration, key, warm));
                    return self.feed();
                }
                if let Err(status) = self.submit(frame, pts, duration, key, warm) {
                    self.fail(status);
                    return false;
                }
                self.drain_outputs();
            }
            Command::Flush(reply) => {
                let status = self.drain();
                let _ = reply.send(status);
            }
        }
        true
    }

    /// Entrega frames en cola mientras el codificador los pida.
    fn feed(&mut self) -> bool {
        while self.need_input > 0
            && let Some((frame, pts, duration, key, warm)) = self.queued.pop_front()
        {
            self.need_input -= 1;
            if let Err(status) = self.submit(frame, pts, duration, key, warm) {
                self.fail(status);
                return false;
            }
        }
        true
    }

    /// Siguiente evento del MFT sin esperar (`None` si no hay).
    fn next_event(&self) -> Result<Option<u32>, ()> {
        let events = self.mft.transform.cast::<IMFMediaEventGenerator>().map_err(|_| ())?;
        // SAFETY: generador válido; consulta sin espera.
        match unsafe { events.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
            // SAFETY: evento válido.
            Ok(event) => Ok(Some(unsafe { event.GetType() }.unwrap_or(0))),
            Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => Ok(None),
            Err(_) => Err(()),
        }
    }

    /// Atiende un evento del MFT asíncrono. `false` si la sesión ya no sirve.
    fn on_event(&mut self, kind: u32) -> bool {
        if debug() {
            eprintln!("[mf] evento {kind}");
        }
        if kind == METransformNeedInput.0 as u32 {
            self.need_input += 1;
            return self.feed();
        }
        if kind == METransformHaveOutput.0 as u32 {
            self.process_output();
        } else if kind == METransformDrainComplete.0 as u32 {
            self.drained = true;
        } else if kind == MEError.0 as u32 {
            self.fail(INVALID_SESSION);
            return false;
        }
        true
    }

    /// Un paso del modelo asíncrono: eventos pendientes y órdenes nuevas, sin
    /// bloquearse en ninguno de los dos (si no, al cerrar se quedaría esperando
    /// un evento que no llega).
    fn async_step(&mut self) -> bool {
        let mut busy = false;
        loop {
            match self.next_event() {
                Ok(Some(kind)) => {
                    busy = true;
                    if !self.on_event(kind) {
                        return false;
                    }
                }
                Ok(None) => break,
                Err(()) => {
                    self.fail(ENCODER_MALFUNCTION);
                    return false;
                }
            }
        }
        let wait = if busy { std::time::Duration::ZERO } else { std::time::Duration::from_millis(1) };
        match self.rx.recv_timeout(wait) {
            Ok(command) => self.handle(command),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => true,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => false,
        }
    }
    fn configure(&mut self) -> i32 {
        if self.started {
            return 0;
        }
        let _lifecycle = LIFECYCLE.lock();
        let props = self.props.lock().clone();
        let t = &self.mft.transform;
        let fps = int(&props, key_expected_frame_rate()).unwrap_or(30).clamp(1, 1000) as u32;
        let bitrate = int(&props, key_average_bit_rate())
            .or_else(|| int(&props, key_constant_bit_rate()))
            .unwrap_or(6_000_000)
            .clamp(1, u32::MAX as i64) as u32;
        let profile = match text(&props, key_profile_level()) {
            _ if self.config.hevc => 1,
            Some(p) if p.contains("Baseline") => H264_PROFILE_BASE,
            Some(p) if p.contains("Main") => H264_PROFILE_MAIN,
            _ => H264_PROFILE_HIGH,
        };
        let (w, h) = (self.config.width, self.config.height);
        // SAFETY: tipos locales recién creados; el MFT es propio de este hilo.
        let result = unsafe {
            (|| -> windows::core::Result<()> {
                if self.mft.d3d && let Some(device) = crate::gfx::Device::shared() {
                    let mut token = 0u32;
                    let mut manager = None;
                    MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
                    if let Some(manager) = manager {
                        manager.ResetDevice(device.raw(), token)?;
                        if t.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize).is_ok() {
                            self.manager = Some(manager);
                        }
                    }
                }
                let output = MFCreateMediaType()?;
                output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                output.SetGUID(&MF_MT_SUBTYPE, if self.config.hevc { &MFVideoFormat_HEVC } else { &MFVideoFormat_H264 })?;
                output.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
                output.SetUINT64(&MF_MT_FRAME_SIZE, pack(w, h))?;
                output.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
                output.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
                output.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                output.SetUINT32(&MF_MT_MPEG2_PROFILE, profile)?;
                output.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
                output.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                output.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_sRGB.0 as u32)?;
                output.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                t.SetOutputType(0, &output, 0)?;
                let input = MFCreateMediaType()?;
                input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
                input.SetUINT64(&MF_MT_FRAME_SIZE, pack(w, h))?;
                input.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
                input.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
                input.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                input.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                t.SetInputType(0, &input, 0)?;
                Ok(())
            })()
        };
        if let Err(e) = result {
            log::warn!("Media Foundation: no se pudo configurar el codificador: {e}");
            if debug() {
                eprintln!("[mf] configurar: {e}");
            }
            return ENCODER_MALFUNCTION;
        }
        let api = t.cast::<ICodecAPI>().ok();
        if let Some(api) = &api {
            if flag(&props, key_real_time()) == Some(true) {
                codec_set(api, &CODECAPI_AVLowLatencyMode, 1);
            }
            if flag(&props, key_allow_frame_reordering()) == Some(false) {
                codec_set(api, &CODECAPI_AVEncMPVDefaultBPictureCount, 0);
            }
            if let Some(gop) = int(&props, key_max_key_frame_interval()) {
                codec_set(api, &CODECAPI_AVEncMPVGOPSize, gop.clamp(1, u32::MAX as i64) as u32);
            }
            if !self.config.hevc && text(&props, key_h264_entropy_mode()).is_some() {
                codec_set(api, &CODECAPI_AVEncH264CABACEnable, 1);
            }
            apply_rate(api, &props);
        }
        self.api = api;
        // SAFETY: MFT configurado; mensajes sin parámetros.
        unsafe {
            let _ = t.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            let _ = t.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            let _ = t.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
        }
        self.started = true;
        0
    }

    fn input_sample(&self, frame: &PixelBuffer) -> windows::core::Result<IMFSample> {
        // SAFETY: muestras y búferes nuevos; la textura es del mismo dispositivo
        // que el gestor DXGI, y en memoria se copia en un búfer de su tamaño.
        unsafe {
            let sample = MFCreateSample()?;
            if self.manager.is_some()
                && (frame.width(), frame.height()) == (self.config.width as usize, self.config.height as usize)
                && let Some((_, texture)) = frame.d3d()
            {
                let buffer = MFCreateDXGISurfaceBuffer(&windows::Win32::Graphics::Direct3D11::ID3D11Texture2D::IID, texture, 0, false)?;
                sample.AddBuffer(&buffer)?;
                return Ok(sample);
            }
            let (w, h) = (self.config.width as usize, self.config.height as usize);
            let size = w * h * 3 / 2;
            let buffer = MFCreateMemoryBuffer(size as u32)?;
            let mut ptr = std::ptr::null_mut();
            buffer.Lock(&mut ptr, None, None)?;
            let dst = std::slice::from_raw_parts_mut(ptr, size);
            dst[..w * h].fill(16);
            dst[w * h..].fill(128);
            if let Some(lock) = frame.lock_read()
                && let (Some(luma), Some(chroma)) = (lock.plane(0), lock.plane(1))
            {
                let (cw, ch) = (w.min(luma.width), h.min(luma.height));
                for y in 0..ch {
                    dst[y * w..][..cw].copy_from_slice(&luma.row(y, cw)[..cw]);
                }
                for y in 0..ch / 2 {
                    dst[w * h + y * w..][..cw & !1].copy_from_slice(&chroma.row(y, cw & !1)[..cw & !1]);
                }
            }
            buffer.Unlock()?;
            buffer.SetCurrentLength(size as u32)?;
            sample.AddBuffer(&buffer)?;
            Ok(sample)
        }
    }

    /// El frame al tamaño de la sesión (escalado en la GPU si llega de otro).
    fn fit(&mut self, frame: PixelBuffer) -> PixelBuffer {
        let (w, h) = (self.config.width, self.config.height);
        let input = (frame.width() as u32, frame.height() as u32);
        if input == (w, h) || !frame.is_planar() {
            return frame;
        }
        let Some((device, source)) = frame.d3d().map(|(d, t)| (d.clone(), t.clone())) else { return frame };
        if self.scaler.as_ref().is_none_or(|s| s.sizes() != (input, (w, h))) {
            self.scaler = crate::gfx::Scaler::new(&device, input, (w, h));
        }
        if self.scaled.as_ref().is_none_or(|p| (p.width, p.height) != (w, h)) {
            self.scaled = crate::buffer::BufferPool::new(
                w,
                h,
                crate::buffer::PIXEL_NV12_VIDEO,
                crate::buffer::ColorMatrix::Bt709,
            );
        }
        let (Some(scaler), Some(pool)) = (&self.scaler, &self.scaled) else { return frame };
        let Some(out) = pool.next() else { return frame };
        match out.d3d() {
            Some((_, target)) if scaler.run(&source, target) => out,
            _ => frame,
        }
    }

    fn submit(&mut self, frame: PixelBuffer, pts: MediaTime, duration: MediaTime, key: bool, warm: bool) -> Result<(), i32> {
        let frame = self.fit(frame);
        let time = pts.to_hns().unwrap_or(0);
        let sample = self.input_sample(&frame).map_err(|_| ENCODER_MALFUNCTION)?;
        // SAFETY: muestra válida recién creada; el MFT es propio de este hilo.
        unsafe {
            let _ = sample.SetSampleTime(time);
            let _ = sample.SetSampleDuration(duration.to_hns().unwrap_or(0).max(1));
            if key && let Some(api) = &self.api {
                codec_set(api, &CODECAPI_AVEncVideoForceKeyFrame, 1);
            }
            if let Err(e) = self.mft.transform.ProcessInput(0, &sample, 0) {
                log::warn!("Media Foundation: frame rechazado: {e}");
                return Err(if e.code() == MF_E_HW_MFT_FAILED_START_STREAMING { INVALID_SESSION } else { ENCODER_MALFUNCTION });
            }
        }
        if warm {
            self.warm.push(time);
        }
        self.pending.push_back(frame);
        while self.pending.len() > 8 {
            self.pending.pop_front();
        }
        Ok(())
    }

    /// Saca todo lo que tenga listo un MFT síncrono.
    fn drain_outputs(&mut self) {
        while self.process_output() {}
    }

    /// Termina lo pendiente (DRAIN) y espera a que salga todo.
    fn drain(&mut self) -> i32 {
        if !self.started {
            return 0;
        }
        if self.mft.asynchronous {
            // Lo que espera en cola entra antes de vaciar.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while !self.queued.is_empty() && std::time::Instant::now() < deadline {
                match self.next_event() {
                    Ok(Some(kind)) => {
                        if !self.on_event(kind) {
                            return INVALID_SESSION;
                        }
                    }
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(1)),
                    Err(()) => return ENCODER_MALFUNCTION,
                }
            }
        }
        // SAFETY: MFT propio; mensaje sin parámetros.
        unsafe {
            let _ = self.mft.transform.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0);
        }
        if self.mft.asynchronous {
            self.drained = false;
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while !self.drained {
                if std::time::Instant::now() >= deadline {
                    return ENCODER_MALFUNCTION;
                }
                match self.next_event() {
                    Ok(Some(kind)) if kind == METransformNeedInput.0 as u32 => self.need_input += 1,
                    Ok(Some(kind)) => {
                        if !self.on_event(kind) {
                            return INVALID_SESSION;
                        }
                    }
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(1)),
                    Err(()) => return ENCODER_MALFUNCTION,
                }
            }
        } else {
            self.drain_outputs();
        }
        // Tras vaciarse, el codificador no vuelve a pedir frames hasta otro inicio de flujo.
        // SAFETY: MFT propio; mensaje sin parámetros.
        unsafe {
            let _ = self.mft.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
        }
        self.pending.clear();
        0
    }
    /// Saca una muestra codificada. `false` si no había ninguna.
    fn process_output(&mut self) -> bool {
        let t = &self.mft.transform;
        // SAFETY: MFT propio; la muestra de salida (si la reservamos nosotros)
        // tiene el tamaño que pide el MFT; las referencias de la estructura de
        // salida se sueltan al acabar.
        unsafe {
            let info = t.GetOutputStreamInfo(0).unwrap_or_default();
            let provides = info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0 as u32) != 0;
            let own = if provides {
                None
            } else {
                let Ok(sample) = MFCreateSample() else { return false };
                let Ok(buffer) = MFCreateMemoryBuffer(info.cbSize.max(1 << 20)) else { return false };
                let _ = sample.AddBuffer(&buffer);
                Some(sample)
            };
            let mut buffers = [MFT_OUTPUT_DATA_BUFFER {
                dwStreamID: 0,
                pSample: std::mem::ManuallyDrop::new(own),
                dwStatus: 0,
                pEvents: std::mem::ManuallyDrop::new(None),
            }];
            let mut status = 0u32;
            let result = t.ProcessOutput(0, &mut buffers, &mut status);
            let sample = std::mem::ManuallyDrop::take(&mut buffers[0].pSample);
            drop(std::mem::ManuallyDrop::take(&mut buffers[0].pEvents));
            match result {
                Ok(()) => {}
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return false,
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    if let Ok(kind) = t.GetOutputAvailableType(0, 0) {
                        let _ = t.SetOutputType(0, &kind, 0);
                    }
                    return true;
                }
                Err(e) => {
                    if debug() {
                        eprintln!("[mf] ProcessOutput: {e}");
                    }
                    log::warn!("Media Foundation: ProcessOutput: {e}");
                    return false;
                }
            }
            let Some(sample) = sample else { return true };
            self.emit(&sample);
            true
        }
    }

    fn emit(&mut self, sample: &IMFSample) {
        if debug() {
            eprintln!("[mf] muestra codificada");
        }
        // SAFETY: muestra de salida válida; el búfer contiguo se bloquea y
        // desbloquea en pareja.
        let (data, pts, dts, key) = unsafe {
            let Ok(buffer) = sample.ConvertToContiguousBuffer() else { return };
            let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
            if buffer.Lock(&mut ptr, None, Some(&mut len)).is_err() || ptr.is_null() {
                return;
            }
            let data = std::slice::from_raw_parts(ptr.cast_const(), len as usize).to_vec();
            let _ = buffer.Unlock();
            let pts = sample.GetSampleTime().unwrap_or(0);
            let dts = sample.GetUINT64(&MFSampleExtension_DecodeTimestamp).map(|d| d as i64).unwrap_or(pts);
            let key = sample.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0;
            (data, pts, dts, key)
        };
        if let Some(i) = self.warm.iter().position(|&w| w == pts) {
            self.warm.swap_remove(i);
            return;
        }
        let (avcc, sets, idr) = crate::nal::annexb_to_avcc(&data, self.config.hevc);
        if !sets.is_empty() {
            self.param_sets = sets;
        }
        let atom = if self.config.hevc { crate::nal::hvcc(&self.param_sets) } else { crate::nal::avcc(&self.param_sets) };
        let atoms = match atom {
            Some(atom) => vec![(if self.config.hevc { "hvcC" } else { "avcC" }.to_string(), atom)],
            None => Vec::new(),
        };
        let sample = SampleBuffer {
            pts: MediaTime::from_hns(pts),
            dts: MediaTime::from_hns(dts),
            duration: MediaTime::INVALID,
            data: SampleData::Encoded { data: avcc.into(), keyframe: key || idr, atoms: Arc::new(atoms) },
        };
        crate::from_system(|| (self.output)(Ok(&sample)));
    }
}
