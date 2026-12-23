//! Implementación de la captura en Windows (ver `capture`).

use crate::capture::{
    Device, Permission, SampleHandler, StreamOptions, StreamTarget, USER_STOPPED, VideoFormat, VideoFormats, Window,
};
use crate::media::{HostClock, SampleBuffer, MediaTime};
use crate::buffer::{BufferPool, ColorMatrix, PixelBuffer, PIXEL_BGRA, PIXEL_NV12_VIDEO};
use crate::gfx::Device as GpuDevice;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, D3D11_TEXTURE2D_DESC, ID3D11Texture2D};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, Interface, PCWSTR, PWSTR};

/// Origen común de los tiempos de captura (el «reloj del sistema» de las muestras).
static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

fn now_time() -> (MediaTime, HostClock) {
    let origin = *ORIGIN;
    let hns = origin.elapsed().as_nanos() / 100;
    (MediaTime::from_hns(hns as i64), HostClock { origin })
}

// ---------- Ventanas ----------

pub(crate) fn windows() -> Vec<Window> {
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` es el `Vec` de `windows`, vivo durante la enumeración.
        let list = unsafe { &mut *(data.0 as *mut Vec<Window>) };
        // SAFETY: consultas de solo lectura sobre una ventana válida.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return true.into();
            }
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
                return true.into();
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            if cloaked != 0 {
                return true.into();
            }
            // Las hay sin título (el cliente de League of Legends, otras apps CEF).
            let len = GetWindowTextLengthW(hwnd).max(0);
            let mut title = vec![0u16; len as usize + 1];
            GetWindowTextW(hwnd, &mut title);
            let mut rect = RECT::default();
            let _ = GetWindowRect(hwnd, &mut rect);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() {
                return true.into();
            }
            list.push(Window {
                id: hwnd.0 as usize as u32,
                title: crate::from_wide(&title),
                app: process_name(pid).map(|name| (name, pid as i32)),
                layer: 0,
                width: (rect.right - rect.left) as f64,
                height: (rect.bottom - rect.top) as f64,
            });
        }
        true.into()
    }
    let mut list: Vec<Window> = Vec::new();
    // SAFETY: la retrollamada recibe el puntero a `list`, vivo durante la llamada.
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut list as isize));
    }
    list
}

fn process_name(pid: u32) -> Option<String> {
    // SAFETY: handle de consulta limitada que se cierra al acabar; búfer local.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(process);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let stem = std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned();
        Some(stem)
    }
}

// ---------- Permisos ----------

fn consent(path: &str) -> Option<String> {
    let (path, name) = (crate::wide(path), crate::wide("Value"));
    let mut buf = [0u16; 32];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: claves terminadas en nulo y búfer local con su tamaño en bytes.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    Some(crate::from_wide(&buf))
}

pub(crate) fn permission(video: bool) -> Permission {
    let base = format!(
        r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{}",
        if video { "webcam" } else { "microphone" }
    );
    let denied = |v: Option<String>| v.is_some_and(|v| v.eq_ignore_ascii_case("Deny"));
    if denied(consent(&base)) || denied(consent(&format!(r"{base}\NonPackaged"))) {
        Permission::Denied
    } else {
        Permission::Authorized
    }
}

// ---------- Dispositivos ----------

const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: windows::core::GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

pub(crate) fn enumerator() -> Option<IMMDeviceEnumerator> {
    crate::com::ensure();
    // SAFETY: crea el enumerador de dispositivos de audio del sistema.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
}

fn describe_audio(device: &IMMDevice) -> Option<Device> {
    // SAFETY: dispositivo válido; las cadenas devueltas se liberan con CoTaskMemFree.
    unsafe {
        let id = device.GetId().ok()?;
        let id_text = id.to_string().ok();
        CoTaskMemFree(Some(id.0 as *const _));
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let name = store
            .GetValue(&FRIENDLY_NAME)
            .ok()
            .and_then(|v| PropVariantToStringAlloc(&v).ok())
            .map(|s| {
                let text = s.to_string().unwrap_or_default();
                CoTaskMemFree(Some(s.0 as *const _));
                text
            })
            .unwrap_or_default();
        Some(Device { id: id_text?, name })
    }
}

/// Algo leído de los dispositivos de audio, con el número de cambios que había
/// avisado Windows y la hora a la que se leyó.
type Read<T> = Option<(u64, Instant, T)>;

struct AudioCache {
    list: Read<Vec<Device>>,
    default: Read<Option<Device>>,
}

/// Aunque Windows no avise de nada, se vuelve a leer pasado este tiempo.
const AUDIO_CACHE_MAX_AGE: Duration = Duration::from_secs(30);

static AUDIO_CACHE: Mutex<AudioCache> = Mutex::new(AudioCache { list: None, default: None });
/// Avisos de Windows de que ha cambiado algún dispositivo de audio.
static AUDIO_CHANGES: AtomicU64 = AtomicU64::new(0);

/// Windows avisa por aquí cuando se enchufa, se quita, se activa, se renombra o
/// pasa a ser el predeterminado un dispositivo de audio.
#[windows::core::implement(IMMNotificationClient)]
struct AudioChanges;

impl AudioChanges_Impl {
    fn changed(&self) -> windows::core::Result<()> {
        AUDIO_CHANGES.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }
}

impl IMMNotificationClient_Impl for AudioChanges_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        self.changed()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.changed()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.changed()
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        self.changed()
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        self.changed()
    }
}

/// Momento actual de los dispositivos de audio: mientras no cambie, lo que se
/// leyó sigue valiendo. `None` si Windows no acepta avisar: hay que consultar.
fn audio_moment() -> Option<u64> {
    struct Watch(#[allow(dead_code)] IMMDeviceEnumerator, #[allow(dead_code)] IMMNotificationClient);
    // SAFETY: el enumerador de audio y su aviso admiten llamadas desde cualquier
    // hilo; aquí sólo se guardan para que sigan vivos lo que dure el proceso.
    unsafe impl Send for Watch {}
    // SAFETY: ver `Send`.
    unsafe impl Sync for Watch {}
    static WATCH: OnceLock<Option<Watch>> = OnceLock::new();
    WATCH
        .get_or_init(|| {
            let enumerator = enumerator()?;
            let client: IMMNotificationClient = AudioChanges.into();
            // SAFETY: ambas interfaces quedan guardadas en `WATCH`, que nunca se suelta.
            unsafe { enumerator.RegisterEndpointNotificationCallback(&client) }.ok()?;
            Some(Watch(enumerator, client))
        })
        .as_ref()
        .map(|_| AUDIO_CHANGES.load(Ordering::Acquire))
}

/// Lo guardado en `slot` si sigue valiendo; si no, lo lee con `read` y lo guarda.
fn cached<T: Clone>(
    moment: Option<u64>,
    slot: impl Fn(&mut AudioCache) -> &mut Read<T>,
    read: impl FnOnce() -> T,
) -> T {
    let Some(moment) = moment else { return read() };
    if let Some((at, read, value)) = slot(&mut AUDIO_CACHE.lock())
        && *at == moment
        && read.elapsed() < AUDIO_CACHE_MAX_AGE
    {
        return value.clone();
    }
    // Se lee sin el cerrojo. Si algo cambia mientras tanto, `moment` ya es
    // antiguo y la próxima vez se vuelve a leer.
    let value = read();
    *slot(&mut AUDIO_CACHE.lock()) = Some((moment, Instant::now(), value.clone()));
    value
}

fn audio_devices() -> Vec<Device> {
    cached(audio_moment(), |cache| &mut cache.list, read_audio_devices)
}

fn read_audio_devices() -> Vec<Device> {
    let Some(enumerator) = enumerator() else { return Vec::new() };
    // SAFETY: colección de dispositivos activos de captura; índices dentro de su tamaño.
    unsafe {
        let Ok(collection) = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else { return Vec::new() };
        let count = collection.GetCount().unwrap_or(0);
        (0..count).filter_map(|i| collection.Item(i).ok()).filter_map(|d| describe_audio(&d)).collect()
    }
}

struct Camera {
    device: Device,
    activate: IMFActivate,
}

fn cameras() -> Vec<Camera> {
    if !crate::com::media_foundation() {
        return Vec::new();
    }
    // SAFETY: atributos locales; el array de activadores lo reserva Media
    // Foundation y se libera con CoTaskMemFree tras tomar cada elemento.
    unsafe {
        let mut attrs = None;
        if MFCreateAttributes(&mut attrs, 1).is_err() {
            return Vec::new();
        }
        let Some(attrs) = attrs else { return Vec::new() };
        let _ = attrs.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID);
        let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        if MFEnumDeviceSources(&attrs, &mut list, &mut count).is_err() || list.is_null() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for i in 0..count as usize {
            let Some(activate) = (*list.add(i)).take() else { continue };
            let text = |key: &windows::core::GUID| {
                let mut value = PWSTR::null();
                let mut len = 0u32;
                activate.GetAllocatedString(key, &mut value, &mut len).ok()?;
                let text = value.to_string().ok();
                CoTaskMemFree(Some(value.0 as *const _));
                text
            };
            let name = text(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME).unwrap_or_default();
            let Some(id) = text(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK) else { continue };
            out.push(Camera { device: Device { id, name }, activate });
        }
        CoTaskMemFree(Some(list as *const _));
        out
    }
}

pub(crate) fn audio_device_name(id: &str) -> Option<String> {
    let enumerator = enumerator()?;
    let wide = crate::wide(id);
    // SAFETY: id terminado en nulo que vive durante la llamada.
    let device = unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }.ok()?;
    describe_audio(&device).map(|d| d.name).filter(|name| !name.is_empty())
}

pub(crate) fn list_devices(video: bool) -> Vec<Device> {
    if video { cameras().into_iter().map(|c| c.device).collect() } else { audio_devices() }
}

pub(crate) fn default_device(video: bool) -> Option<Device> {
    if video {
        return cameras().into_iter().next().map(|c| c.device);
    }
    cached(audio_moment(), |cache| &mut cache.default, read_default_microphone)
}

fn read_default_microphone() -> Option<Device> {
    let enumerator = enumerator()?;
    // SAFETY: consulta del micrófono predeterminado.
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }.ok()?;
    describe_audio(&device)
}

// ---------- Audio (WASAPI) ----------

/// Formato float32 intercalado de `channels` canales a `rate`.
pub(crate) fn float_format(rate: u32, channels: u16) -> WAVEFORMATEXTENSIBLE {
    let block = channels * 4;
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: 0xFFFE, // WAVE_FORMAT_EXTENSIBLE
            nChannels: channels,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * block as u32,
            nBlockAlign: block,
            wBitsPerSample: 32,
            cbSize: 22,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 },
        dwChannelMask: if channels == 2 { 0x3 } else { 0x4 },
        SubFormat: windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
    }
}

#[windows::core::implement(IActivateAudioInterfaceCompletionHandler)]
struct Activated(std::sync::mpsc::SyncSender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
    fn ActivateCompleted(&self, _: windows::core::Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        let _ = self.0.try_send(());
        Ok(())
    }
}

/// Cliente de audio en bucle de un árbol de procesos (Windows 10 2004 / 11):
/// con `include`, sólo el sonido de `pid` y sus hijos; sin él, el de todo el
/// sistema salvo ese árbol. `None` si el sistema no lo admite.
fn process_loopback_client(pid: u32, include: bool) -> Option<IAudioClient> {
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
    use windows::Win32::System::Com::BLOB;
    use windows::Win32::System::Variant::VT_BLOB;
    let params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: if include {
                    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE
                } else {
                    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE
                },
            },
        },
    };
    // La PROPVARIANT apunta a `params` (no es suya): no se suelta.
    let variant = std::mem::ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB { cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: (&raw const params).cast_mut().cast() },
                },
            }),
        },
    });
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let handler: IActivateAudioInterfaceCompletionHandler = Activated(tx).into();
    // SAFETY: `params` y la PROPVARIANT viven hasta que la activación termina
    // (se espera a la retrollamada antes de salir).
    unsafe {
        let operation = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&*variant),
            &handler,
        )
        .ok()?;
        rx.recv_timeout(Duration::from_secs(5)).ok()?;
        let mut result = windows::core::HRESULT(0);
        let mut client: Option<windows::core::IUnknown> = None;
        operation.GetActivateResult(&mut result, &mut client).ok()?;
        result.ok().ok()?;
        client?.cast().ok()
    }
}

/// El audio del sistema se está capturando sin poder excluir el de SignalFrame.
pub(crate) static LOOPBACK_HAS_OWN_AUDIO: AtomicBool = AtomicBool::new(false);

/// Hilo que lee de un cliente de audio de WASAPI y entrega bloques float32.
fn audio_loop(device: IMMDevice, loopback: bool, rate: u32, handler: Arc<dyn SampleHandler>, stop: Arc<AtomicBool>) -> Result<(), String> {
    let format = float_format(rate, 2);
    // SAFETY: cliente de audio del dispositivo; el formato vive durante la
    // inicialización y los búferes de captura se devuelven tras copiarlos.
    unsafe {
        // El sonido del sistema, sin el de SignalFrame (como en macOS); si Windows
        // no lo admite, el de la salida predeterminada entero.
        let own = if loopback { process_loopback_client(std::process::id(), false) } else { None };
        if loopback {
            LOOPBACK_HAS_OWN_AUDIO.store(own.is_none(), Ordering::Relaxed);
        }
        if loopback && own.is_none() {
            log::info!("Audio del sistema: Windows no permite excluir el de SignalFrame; se captura la salida entera");
        }
        let client: IAudioClient = match own {
            Some(client) => client,
            None => device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?,
        };
        let mut flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        if loopback {
            flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
        }
        let mut client = client;
        if let Err(e) = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, (&raw const format).cast(), None) {
            if !loopback {
                return Err(e.to_string());
            }
            // El cliente sin SignalFrame no aceptó el formato: la salida entera.
            log::info!("Audio del sistema: sin exclusión de SignalFrame ({e})");
            LOOPBACK_HAS_OWN_AUDIO.store(true, Ordering::Relaxed);
            client = device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
            client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, (&raw const format).cast(), None)
                .map_err(|e| e.to_string())?;
        }
        if !loopback {
            return pump(&client, rate, &handler, &|| !stop.load(Ordering::Acquire));
        }
        // La salida predeterminada puede cambiar (auriculares, HDMI…): el bucle
        // de la anterior se quedaría mudo. Se termina y el motor la reabre.
        let output = default_render_id();
        let (changed, last_check) = (AtomicBool::new(false), Mutex::new(Instant::now()));
        let keep = || {
            if stop.load(Ordering::Acquire) {
                return false;
            }
            let mut last = last_check.lock();
            if last.elapsed() >= Duration::from_secs(1) {
                *last = Instant::now();
                if default_render_id() != output {
                    changed.store(true, Ordering::Relaxed);
                    return false;
                }
            }
            true
        };
        pump(&client, rate, &handler, &keep)?;
        if changed.load(Ordering::Relaxed) {
            return Err("cambió la salida de audio predeterminada".into());
        }
        Ok(())
    }
}

/// Id de la salida de audio predeterminada (para notar que cambia).
pub(crate) fn default_render_id() -> Option<String> {
    let enumerator = enumerator()?;
    // SAFETY: consulta del dispositivo predeterminado; la cadena se libera tras copiarla.
    unsafe {
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let id = device.GetId().ok()?;
        let text = id.to_string().ok();
        CoTaskMemFree(Some(id.0 as *const _));
        text
    }
}

/// Sonido de `pid` y de sus procesos hijos (el navegador de las fuentes web)
/// mientras `keep` devuelva `true`.
pub(crate) fn process_tree_audio(pid: u32, rate: u32, handler: &Arc<dyn SampleHandler>, keep: &dyn Fn() -> bool) -> Result<(), String> {
    loopback_audio(pid, true, rate, handler, keep)
}

/// Sonido de SignalFrame (`include`) o el de todo lo demás.
#[cfg(test)]
pub(crate) fn own_process_audio(include: bool, rate: u32, handler: &Arc<dyn SampleHandler>, keep: &dyn Fn() -> bool) -> Result<(), String> {
    loopback_audio(std::process::id(), include, rate, handler, keep)
}

fn loopback_audio(pid: u32, include: bool, rate: u32, handler: &Arc<dyn SampleHandler>, keep: &dyn Fn() -> bool) -> Result<(), String> {
    let client = process_loopback_client(pid, include).ok_or("Windows no admite capturar el audio de un proceso")?;
    let format = float_format(rate, 2);
    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    // SAFETY: el formato vive durante la inicialización.
    unsafe {
        client
            .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, (&raw const format).cast(), None)
            .map_err(|e| e.to_string())?;
    }
    pump(&client, rate, handler, keep)
}

/// Proceso raíz de una aplicación: el que se llama `name` y cuyo padre no
/// (Discord o un navegador abren varios con el mismo nombre).
fn app_pid(name: &str) -> Option<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    let mut found: Vec<(u32, u32)> = Vec::new();
    // SAFETY: la instantánea se cierra al acabar y `entry` lleva su tamaño.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let file = crate::from_wide(&entry.szExeFile);
            let stem = std::path::Path::new(&file).file_stem().map(|s| s.to_string_lossy());
            if stem.is_some_and(|stem| stem.eq_ignore_ascii_case(name)) {
                found.push((entry.th32ProcessID, entry.th32ParentProcessID));
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(snapshot);
    }
    let root = found.iter().find(|(_, parent)| !found.iter().any(|(pid, _)| pid == parent));
    root.or(found.first()).map(|(pid, _)| *pid)
}

/// Hilo de `capture::AppAudio`.
pub(crate) fn spawn_app_audio(name: String, rate: u32, handler: Arc<dyn SampleHandler>, stop: Arc<AtomicBool>) {
    crate::process::spawn_detached("signalframe-app-audio", move || {
        crate::com::ensure();
        crate::process::set_thread_qos(crate::process::ThreadQos::UserInteractive);
        let mut warned = 0;
        while !stop.load(Ordering::Acquire) {
            if let Some(pid) = app_pid(&name) {
                let last = std::cell::Cell::new(Instant::now());
                let keep = || {
                    if stop.load(Ordering::Acquire) {
                        return false;
                    }
                    if last.get().elapsed() < Duration::from_secs(2) {
                        return true;
                    }
                    last.set(Instant::now());
                    process_name(pid).is_some_and(|now| now.eq_ignore_ascii_case(&name))
                };
                if let Err(e) = process_tree_audio(pid, rate, &handler, &keep)
                    && warned != pid
                {
                    log::warn!("No se pudo capturar el audio de {name}: {e}");
                    warned = pid;
                }
            }
            // La aplicación no está abierta (o falló): se busca cada dos segundos.
            for _ in 0..20 {
                if stop.load(Ordering::Acquire) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    });
}

pub(crate) fn foreground() -> Option<crate::capture::Foreground> {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: consultas de solo lectura; una ventana que se cierre a la vez sólo las hace fallar.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let app = process_name(pid)?;
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).ok()?;
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let screen = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool();
        let area = info.rcMonitor;
        // El escritorio también ocupa toda la pantalla.
        let fullscreen = screen
            && !app.eq_ignore_ascii_case("explorer")
            && rect.left <= area.left
            && rect.top <= area.top
            && rect.right >= area.right
            && rect.bottom >= area.bottom;
        Some(crate::capture::Foreground { app, own: pid == std::process::id(), fullscreen })
    }
}

/// Lee de un cliente de audio ya inicializado (float32 estéreo a `rate`) y
/// entrega bloques a `handler` mientras `keep` devuelva `true`.
fn pump(client: &IAudioClient, rate: u32, handler: &Arc<dyn SampleHandler>, keep: &dyn Fn() -> bool) -> Result<(), String> {
    // SAFETY: cliente inicializado; los búferes de captura se devuelven tras copiarlos.
    unsafe {
        let capture: IAudioCaptureClient = client.GetService().map_err(|e| e.to_string())?;
        client.Start().map_err(|e| e.to_string())?;
        while keep() {
            std::thread::sleep(Duration::from_millis(5));
            loop {
                let Ok(size) = capture.GetNextPacketSize() else { break };
                if size == 0 {
                    break;
                }
                let mut data = std::ptr::null_mut();
                let (mut frames, mut buf_flags) = (0u32, 0u32);
                if capture.GetBuffer(&mut data, &mut frames, &mut buf_flags, None, None).is_err() {
                    break;
                }
                let count = frames as usize * 2;
                let samples: Arc<[f32]> = if buf_flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    vec![0.0; count].into()
                } else {
                    std::slice::from_raw_parts(data.cast::<f32>(), count).into()
                };
                let _ = capture.ReleaseBuffer(frames);
                let (now, clock) = now_time();
                // El bloque empezó a sonar `frames` antes de ahora.
                let start = MediaTime::from_hns(now.value - frames as i64 * 10_000_000 / rate as i64);
                let sample = SampleBuffer::audio(samples, 2, rate, start);
                crate::from_system(|| handler.audio(&sample, Some(&clock)));
            }
        }
        let _ = client.Stop();
    }
    Ok(())
}

fn spawn_audio(device: IMMDevice, loopback: bool, rate: u32, handler: Arc<dyn SampleHandler>, stop: Arc<AtomicBool>, failed: Arc<Mutex<Option<isize>>>) {
    struct SendDevice(IMMDevice);
    // SAFETY: los dispositivos de MMDevice son objetos COM libres de hilos.
    unsafe impl Send for SendDevice {}
    let device = SendDevice(device);
    crate::process::spawn_detached(if loopback { "signalframe-loopback" } else { "signalframe-mic" }, move || {
        let device = device;
        crate::process::set_thread_qos(crate::process::ThreadQos::UserInteractive);
        if let Err(e) = audio_loop(device.0, loopback, rate, handler, stop) {
            log::warn!("WASAPI: captura de audio terminada: {e}");
            *failed.lock() = Some(-1);
        }
    });
}

// ---------- Pantallas y ventanas (Windows.Graphics.Capture) ----------

struct Capture {
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    item: GraphicsCaptureItem,
}

/// Captura en marcha de pantalla, ventana o audio del sistema.
pub(crate) struct Stream {
    capture: Mutex<Option<Capture>>,
    audio: Option<(IMMDevice, u32)>,
    handler: Arc<dyn SampleHandler>,
    stop: Arc<AtomicBool>,
    stopped: Arc<Mutex<Option<isize>>>,
    interval_hns: Arc<AtomicI64>,
    started: AtomicBool,
    setup: Mutex<Option<Box<dyn FnOnce() -> Option<Capture> + Send>>>,
}

// SAFETY: los objetos de WinRT/COM que guarda son libres de hilos (el pool de
// frames se crea con `CreateFreeThreaded`) y están protegidos por Mutex.
unsafe impl Send for Stream {}
// SAFETY: ver `Send`.
unsafe impl Sync for Stream {}

fn hmonitor(id: u32) -> Option<HMONITOR> {
    crate::draw::displays().into_iter().find(|d| d.id == id).map(|d| HMONITOR(d.handle as *mut _))
}

fn capture_item(target: &StreamTarget) -> Option<GraphicsCaptureItem> {
    let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().ok()?;
    // SAFETY: monitor o ventana válidos en el momento de la llamada.
    unsafe {
        match target {
            StreamTarget::Display { id, .. } => interop.CreateForMonitor(hmonitor(*id)?).ok(),
            StreamTarget::Window(id) => interop.CreateForWindow(HWND(*id as usize as *mut _)).ok(),
            StreamTarget::SystemAudio => None,
        }
    }
}

pub(crate) fn winrt_device(device: &GpuDevice) -> Option<IDirect3DDevice> {
    let dxgi: IDXGIDevice = device.raw().cast().ok()?;
    // SAFETY: dispositivo DXGI válido.
    let inspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }.ok()?;
    inspectable.cast().ok()
}

/// Copia el frame de WGC a un buffer propio del pool (la textura del frame
/// vuelve al pool de WGC en cuanto se suelta).
fn copy_frame(device: &GpuDevice, pools: &Mutex<Option<BufferPool>>, source: &ID3D11Texture2D, w: u32, h: u32) -> Option<PixelBuffer> {
    let mut pool = pools.lock();
    if pool.as_ref().is_none_or(|p| (p.width, p.height) != (w, h)) {
        *pool = BufferPool::new(w, h, PIXEL_BGRA, ColorMatrix::Bt709);
    }
    let buffer = pool.as_ref()?.next()?;
    let (_, target) = buffer.d3d()?;
    let region = D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
    // SAFETY: recursos del mismo dispositivo; la región cabe en ambos.
    unsafe { device.context().CopySubresourceRegion(target, 0, 0, 0, 0, source, 0, Some(&region)) };
    Some(buffer)
}

impl Stream {
    pub(crate) fn build(target: &StreamTarget, options: StreamOptions, handler: Arc<dyn SampleHandler>) -> Option<Self> {
        crate::com::ensure();
        let audio = match (target, options.audio_rate) {
            (StreamTarget::SystemAudio, rate) => {
                // SAFETY: consulta del dispositivo de salida predeterminado.
                let device = unsafe { enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole) }.ok()?;
                Some((device, rate.unwrap_or(48_000)))
            }
            (_, Some(rate)) => {
                // SAFETY: ver arriba.
                unsafe { enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole) }.ok().map(|d| (d, rate))
            }
            _ => None,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::new(Mutex::new(None));
        let interval_hns = Arc::new(AtomicI64::new(options.interval.to_hns().unwrap_or(0)));
        let mut setup: Option<Box<dyn FnOnce() -> Option<Capture> + Send>> = None;
        if !matches!(target, StreamTarget::SystemAudio) {
            let item = capture_item(target)?;
            let cursor = matches!(target, StreamTarget::Display { cursor: true, .. });
            let device = GpuDevice::shared()?;
            let (handler, stopped, interval) = (handler.clone(), stopped.clone(), interval_hns.clone());
            struct SendItem(GraphicsCaptureItem);
            // SAFETY: los elementos de captura son objetos WinRT ágiles.
            unsafe impl Send for SendItem {}
            impl SendItem {
                fn into_inner(self) -> GraphicsCaptureItem {
                    self.0
                }
            }
            let item = SendItem(item);
            setup = Some(Box::new(move || {
                let item = item.into_inner();
                start_capture(item, cursor, device, handler, stopped, interval)
            }));
        }
        Some(Self {
            capture: Mutex::new(None),
            audio,
            handler,
            stop,
            stopped,
            interval_hns,
            started: AtomicBool::new(false),
            setup: Mutex::new(setup),
        })
    }

    pub(crate) fn start(&self) {
        if self.started.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(setup) = self.setup.lock().take() {
            match setup() {
                Some(capture) => *self.capture.lock() = Some(capture),
                None => *self.stopped.lock() = Some(-1),
            }
        }
        if let Some((device, rate)) = &self.audio {
            spawn_audio(device.clone(), true, *rate, self.handler.clone(), self.stop.clone(), self.stopped.clone());
        }
    }

    pub(crate) fn stopped_by_system(&self) -> Option<isize> {
        *self.stopped.lock()
    }

    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(capture) = self.capture.lock().take() {
            let _ = capture.session.Close();
            let _ = capture.pool.Close();
            drop(capture.item);
        }
    }

    pub(crate) fn set_frame_interval(&self, interval: MediaTime) {
        let hns = interval.to_hns().unwrap_or(0);
        self.interval_hns.store(hns, Ordering::Relaxed);
        if let Some(capture) = self.capture.lock().as_ref() {
            limit_updates(&capture.session, hns);
        }
    }
}

/// Windows 11 24H2+: que WGC no despierte en cada refresco de la pantalla
/// (144 Hz) si se piden menos fps. Un poco por debajo del intervalo pedido:
/// quien manda es el filtro por tiempo del handler, con su margen de 2 ms.
pub(crate) fn limit_updates(session: &GraphicsCaptureSession, interval_hns: i64) {
    const SLACK_HNS: i64 = 30_000; // 3 ms
    let min = (interval_hns - SLACK_HNS).max(0);
    let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: min });
}

fn start_capture(
    item: GraphicsCaptureItem,
    cursor: bool,
    device: GpuDevice,
    handler: Arc<dyn SampleHandler>,
    stopped: Arc<Mutex<Option<isize>>>,
    interval: Arc<AtomicI64>,
) -> Option<Capture> {
    let winrt = winrt_device(&device)?;
    let size = item.Size().ok()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size).ok()?;
    let session = pool.CreateCaptureSession(&item).ok()?;
    let _ = session.SetIsCursorCaptureEnabled(cursor);
    // Sin el borde amarillo (Windows 11; en versiones anteriores no se puede quitar).
    let _ = session.SetIsBorderRequired(false);
    limit_updates(&session, interval.load(Ordering::Relaxed));
    let buffers = Arc::new(Mutex::new(None::<BufferPool>));
    let last = Arc::new(Mutex::new(None::<Instant>));
    let current = Arc::new(Mutex::new(size));
    struct Agile(IDirect3DDevice);
    // SAFETY: el dispositivo WinRT de Direct3D envuelve un dispositivo D3D11 libre de hilos.
    unsafe impl Send for Agile {}
    // SAFETY: ver Send.
    unsafe impl Sync for Agile {}
    impl Agile {
        fn get(&self) -> &IDirect3DDevice {
            &self.0
        }
    }
    let winrt_for_handler = Agile(winrt.clone());
    let arrived = TypedEventHandler::<Direct3D11CaptureFramePool, windows::core::IInspectable>::new(move |pool, _| {
        let Some(pool) = pool.as_ref() else { return Ok(()) };
        let Ok(frame) = pool.TryGetNextFrame() else { return Ok(()) };
        let content = frame.ContentSize()?;
        {
            // La ventana cambió de tamaño: el pool se rehace al nuevo.
            let mut current = current.lock();
            if (content.Width, content.Height) != (current.Width, current.Height) {
                *current = content;
                let _ = pool.Recreate(winrt_for_handler.get(), DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, content);
            }
        }
        let min = Duration::from_nanos(interval.load(Ordering::Relaxed).max(0) as u64 * 100);
        {
            let mut last = last.lock();
            let now = Instant::now();
            // Margen de 2 ms: con el refresco de la pantalla justo en el límite no se pierden frames.
            if last.is_some_and(|t| now.saturating_duration_since(t) + Duration::from_millis(2) < min) {
                return Ok(());
            }
            *last = Some(now);
        }
        let surface = frame.Surface()?;
        let access: IDirect3DDxgiInterfaceAccess = surface.cast()?;
        // SAFETY: la superficie del frame es una textura D3D11 de nuestro dispositivo.
        let texture: ID3D11Texture2D = unsafe { access.GetInterface()? };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: textura válida; sólo lee su descripción.
        unsafe { texture.GetDesc(&mut desc) };
        let w = (content.Width.max(2) as u32).min(desc.Width) & !1;
        let h = (content.Height.max(2) as u32).min(desc.Height) & !1;
        let Some(buffer) = copy_frame(&device, &buffers, &texture, w, h) else { return Ok(()) };
        drop(frame);
        let (pts, clock) = now_time();
        let sample = SampleBuffer::image(buffer, pts, MediaTime::INVALID);
        crate::from_system(|| handler.video(&sample, Some(&clock)));
        Ok(())
    });
    pool.FrameArrived(&arrived).ok()?;
    let closed = TypedEventHandler::<GraphicsCaptureItem, windows::core::IInspectable>::new(move |_, _| {
        *stopped.lock() = Some(USER_STOPPED);
        Ok(())
    });
    let _ = item.Closed(&closed);
    session.StartCapture().ok()?;
    Some(Capture { session, pool, item })
}

// ---------- Cámaras y micrófonos ----------

/// Sesión de cámara (Media Foundation) o micrófono (WASAPI).
pub(crate) struct Session {
    video: bool,
    device: Device,
    canvas: Option<(u32, u32)>,
    pixel_format: u32,
    audio_rate: u32,
    handler: Arc<dyn SampleHandler>,
    stop: Mutex<Option<Arc<AtomicBool>>>,
    running: Arc<AtomicBool>,
}

impl Session {
    pub(crate) fn build(
        video: bool,
        canvas: Option<(u32, u32)>,
        device: Device,
        pixel_format: u32,
        audio_rate: u32,
        handler: Arc<dyn SampleHandler>,
    ) -> Option<Self> {
        Some(Self {
            video,
            device,
            canvas,
            pixel_format,
            audio_rate,
            handler,
            stop: Mutex::new(None),
            running: Arc::new(AtomicBool::new(false)),
        })
    }

    pub(crate) fn video(&self) -> bool {
        self.video
    }

    pub(crate) fn device(&self) -> &Device {
        &self.device
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    pub(crate) fn start(&self) {
        let mut slot = self.stop.lock();
        if slot.is_some() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        *slot = Some(stop.clone());
        self.running.store(true, Ordering::Release);
        let running = self.running.clone();
        if self.video {
            let (id, canvas, format, handler) =
                (self.device.id.clone(), self.canvas, self.pixel_format, self.handler.clone());
            crate::process::spawn_detached("signalframe-camera", move || {
                crate::process::set_thread_qos(crate::process::ThreadQos::UserInteractive);
                if let Err(e) = camera_loop(&id, canvas, format, handler, &stop) {
                    log::warn!("Cámara: {e}");
                }
                running.store(false, Ordering::Release);
            });
        } else {
            let Some(enumerator) = enumerator() else { return };
            let wide = crate::wide(&self.device.id);
            // SAFETY: identificador terminado en nulo.
            let Ok(device) = (unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }) else { return };
            let failed = Arc::new(Mutex::new(None));
            spawn_audio(device, false, self.audio_rate, self.handler.clone(), stop, failed);
        }
    }

    pub(crate) fn stop(&self) {
        if let Some(stop) = self.stop.lock().take() {
            stop.store(true, Ordering::Release);
        }
        self.running.store(false, Ordering::Release);
    }
}

const FIRST_VIDEO_STREAM: u32 = 0xFFFF_FFFC;

/// Suelta la cámara por cualquier salida: si no, la siguiente apertura la
/// encontraría ocupada.
struct OpenCamera(IMFMediaSource);

impl Drop for OpenCamera {
    fn drop(&mut self) {
        // SAFETY: fuente válida; cerrarla dos veces sólo devuelve un error.
        let _ = unsafe { self.0.Shutdown() };
    }
}

/// Formatos de cada cámara por su id. Leerlos obliga a activar el dispositivo: se
/// hace una vez y, si la captura la abre, los publica ella (con el activo).
static FORMATS: Mutex<std::collections::BTreeMap<String, VideoFormats>> = Mutex::new(std::collections::BTreeMap::new());

/// Nombre del formato de píxel de un tipo de Media Foundation: los cuatro
/// caracteres de su FOURCC (o el de los RGB, que usan un número de D3DFORMAT).
fn subtype_name(subtype: windows::core::GUID) -> String {
    match subtype.data1 {
        20 => "RGB24".into(),
        21 | 22 => "RGB32".into(),
        code => {
            let text: String =
                code.to_le_bytes().iter().map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '?' }).collect();
            text.trim_end().to_string()
        }
    }
}

fn ratio((num, den): (u32, u32)) -> f64 {
    if den > 0 { f64::from(num) / f64::from(den) } else { 0.0 }
}

/// Ancho, alto, fps y formato de píxel de un tipo de vídeo.
fn describe_type(kind: &IMFMediaType) -> Option<(u32, u32, f64, String)> {
    // SAFETY: tipo de Media Foundation válido; sólo se leen sus atributos.
    unsafe {
        let (width, height) = unpack(kind.GetUINT64(&MF_MT_FRAME_SIZE).ok()?);
        let fps = ratio(unpack(kind.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0)));
        let pixel = kind.GetGUID(&MF_MT_SUBTYPE).map(subtype_name).unwrap_or_default();
        (width > 0 && height > 0).then_some((width, height, fps, pixel))
    }
}

/// Formatos nativos que ofrece un lector ya abierto.
fn native_formats(reader: &IMFSourceReader) -> Vec<VideoFormat> {
    (0..)
        // SAFETY: lector válido; el índice que se pasa del final devuelve error.
        .map_while(|i| unsafe { reader.GetNativeMediaType(FIRST_VIDEO_STREAM, i) }.ok())
        .filter_map(|kind| describe_type(&kind))
        .map(|(width, height, fps, pixel_format)| VideoFormat { width, height, pixel_format, rates: vec![(fps, fps)] })
        .collect()
}

/// Formatos que ofrece una cámara conectada (la predeterminada sin `id`).
pub(crate) fn video_formats(id: Option<&str>) -> VideoFormats {
    let list = cameras();
    let camera = match id {
        Some(id) => list.into_iter().find(|c| c.device.id == id),
        None => list.into_iter().next(),
    };
    let Some(camera) = camera else { return VideoFormats::default() };
    let known = FORMATS.lock().get(&camera.device.id).cloned();
    if let Some(known) = known {
        return known;
    }
    // SAFETY: fuente creada, consultada y cerrada en este hilo.
    let formats = unsafe {
        let Ok(source) = camera.activate.ActivateObject::<IMFMediaSource>() else { return VideoFormats::default() };
        let formats = MFCreateSourceReaderFromMediaSource(&source, None).map(|reader| native_formats(&reader)).unwrap_or_default();
        let _ = source.Shutdown();
        VideoFormats { formats, active: None }
    };
    if !formats.formats.is_empty() {
        // La captura pudo publicarlos entretanto, con el formato activo.
        FORMATS.lock().entry(camera.device.id).or_insert_with(|| formats.clone());
    }
    formats
}

/// Anota el formato en uso de una cámara mientras vive.
struct ActiveFormat(String);

impl ActiveFormat {
    fn publish(id: &str, formats: Vec<VideoFormat>, active: Option<(u32, u32, Option<f64>)>) -> Self {
        FORMATS.lock().insert(id.to_string(), VideoFormats { formats, active });
        Self(id.to_string())
    }
}

impl Drop for ActiveFormat {
    fn drop(&mut self) {
        if let Some(formats) = FORMATS.lock().get_mut(&self.0) {
            formats.active = None;
        }
    }
}

fn unpack(value: u64) -> (u32, u32) {
    ((value >> 32) as u32, value as u32)
}

/// Lee la cámara con un `IMFSourceReader` síncrono y entrega frames NV12.
fn camera_loop(id: &str, canvas: Option<(u32, u32)>, _format: u32, handler: Arc<dyn SampleHandler>, stop: &AtomicBool) -> Result<(), String> {
    let camera = cameras().into_iter().find(|c| c.device.id == id).ok_or("la cámara ya no está conectada")?;
    // SAFETY: objetos de Media Foundation creados y usados en este hilo; los
    // búferes se bloquean y desbloquean en pareja.
    unsafe {
        let source: IMFMediaSource = camera.activate.ActivateObject().map_err(|e| e.to_string())?;
        let open = OpenCamera(source.clone());
        // Abrirla puede tardar segundos: quizá ya no haga falta.
        if stop.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 2).map_err(|e| e.to_string())?;
        let attrs = attrs.ok_or("atributos")?;
        // Decodificación (MJPEG) y conversión a NV12 en la GPU; si no se
        // puede, en la CPU como siempre.
        let mut gpu = crate::mf_gpu::GpuFrames::new().filter(|gpu| gpu.configure(&attrs));
        if gpu.is_none() {
            let _ = attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
        }
        let reader = match MFCreateSourceReaderFromMediaSource(&source, &attrs) {
            Ok(reader) => reader,
            Err(_) if gpu.is_some() => {
                gpu = None;
                let _ = attrs.DeleteAllItems();
                let _ = attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
                MFCreateSourceReaderFromMediaSource(&source, &attrs).map_err(|e| e.to_string())?
            }
            Err(e) => return Err(e.to_string()),
        };
        // El formato nativo más cercano al lienzo (alto y fps).
        let (want_h, want_fps) = canvas.unwrap_or((1080, 30));
        let mut best: Option<(i64, IMFMediaType)> = None;
        for i in 0.. {
            let Ok(native) = reader.GetNativeMediaType(FIRST_VIDEO_STREAM, i) else { break };
            let (_, h) = unpack(native.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0));
            let (num, den) = unpack(native.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0));
            let fps = if den > 0 { num as f64 / den as f64 } else { 0.0 };
            let score = (h as i64 - want_h as i64).abs() * 10 + ((fps - want_fps as f64).abs() * 100.0) as i64
                + if h < want_h.min(720) { 100_000 } else { 0 };
            if best.as_ref().is_none_or(|(s, _)| score < *s) {
                best = Some((score, native));
            }
        }
        if let Some((_, native)) = &best {
            let _ = reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, native);
        }
        let in_use = best.as_ref().and_then(|(_, native)| describe_type(native)).map(|(w, h, fps, _)| (w, h, (fps > 0.0).then_some(fps)));
        let _active = ActiveFormat::publish(id, native_formats(&reader), in_use);
        let out = MFCreateMediaType().map_err(|e| e.to_string())?;
        out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e.to_string())?;
        out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).map_err(|e| e.to_string())?;
        reader.SetCurrentMediaType(FIRST_VIDEO_STREAM, None, &out).map_err(|e| e.to_string())?;
        let current = reader.GetCurrentMediaType(FIRST_VIDEO_STREAM).map_err(|e| e.to_string())?;
        let (w, h) = unpack(current.GetUINT64(&MF_MT_FRAME_SIZE).map_err(|e| e.to_string())?);
        let (w, h) = (w as usize & !1, h as usize & !1);
        let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32 as isize).unwrap_or(w as isize).unsigned_abs();
        while !stop.load(Ordering::Acquire) {
            let (mut index, mut flags, mut ts) = (0u32, 0u32, 0i64);
            let mut sample = None;
            reader
                .ReadSample(FIRST_VIDEO_STREAM, 0, Some(&mut index), Some(&mut flags), Some(&mut ts), Some(&mut sample))
                .map_err(|e| e.to_string())?;
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 || flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err("la cámara dejó de enviar imagen".into());
            }
            let Some(sample) = sample else { continue };
            if let Some(frame) = gpu.as_mut().and_then(|gpu| gpu.frame(&sample, w as u32, h as u32)) {
                let (pts, clock) = now_time();
                let sample = SampleBuffer::image(frame, pts, MediaTime::INVALID);
                crate::from_system(|| handler.video(&sample, Some(&clock)));
                continue;
            }
            let Ok(buffer) = sample.ConvertToContiguousBuffer() else { continue };
            let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
            if buffer.Lock(&mut ptr, None, Some(&mut len)).is_err() || ptr.is_null() {
                continue;
            }
            let src = std::slice::from_raw_parts(ptr.cast_const(), len as usize);
            let stride = stride.max(w);
            let mut data = vec![0u8; w * h + w * (h / 2)];
            let ok = src.len() >= stride * h + stride * (h / 2);
            if ok {
                for y in 0..h {
                    data[y * w..][..w].copy_from_slice(&src[y * stride..][..w]);
                }
                for y in 0..h / 2 {
                    data[w * h + y * w..][..w].copy_from_slice(&src[stride * h + y * stride..][..w]);
                }
            }
            let _ = buffer.Unlock();
            if !ok {
                continue;
            }
            let Some(frame) =
                PixelBuffer::from_bytes(w, h, PIXEL_NV12_VIDEO, ColorMatrix::Bt709, data)
            else {
                continue;
            };
            let (pts, clock) = now_time();
            let sample = SampleBuffer::image(frame, pts, MediaTime::INVALID);
            crate::from_system(|| handler.video(&sample, Some(&clock)));
        }
        drop(open);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Los dispositivos de audio se leen una vez y otra tras cada aviso de Windows.
    #[test]
    fn audio_devices_are_read_again_only_after_a_change() {
        let _guard = AUDIO_TEST.lock();
        assert!(audio_moment().is_some(), "Windows no acepta avisar de los cambios");
        // Si algo cambia de verdad durante la prueba, se repite.
        for _ in 0..5 {
            let before = audio_moment();
            let first = audio_devices();
            let mut reads = 0;
            let again = cached(before, |cache| &mut cache.list, || {
                reads += 1;
                Vec::new()
            });
            if audio_moment() != before {
                continue;
            }
            assert_eq!((again, reads), (first.clone(), 0));
            AUDIO_CHANGES.fetch_add(1, Ordering::AcqRel);
            assert_eq!(audio_devices(), read_audio_devices());
            let fresh = cached(audio_moment(), |cache| &mut cache.default, read_default_microphone);
            assert_eq!(fresh, default_device(false));
            return;
        }
        panic!("los dispositivos de audio no dejan de cambiar");
    }

    static AUDIO_TEST: Mutex<()> = Mutex::new(());

    struct Count(std::sync::atomic::AtomicUsize);
    impl SampleHandler for Count {
        fn video(&self, _: &SampleBuffer, _: Option<&HostClock>) {}
        fn audio(&self, sample: &SampleBuffer, _: Option<&HostClock>) {
            use crate::media::SampleBufferExt;
            self.0.fetch_add(sample.sample_count(), Ordering::Relaxed);
        }
    }

    /// `SIGNALFRAME_APP=Discord cargo test -p signalframe-platform -- --ignored app_audio`
    #[test]
    #[ignore = "necesita una aplicación abierta (SIGNALFRAME_APP)"]
    fn app_audio_delivers_samples() {
        let app = std::env::var("SIGNALFRAME_APP").expect("SIGNALFRAME_APP");
        let count = Arc::new(Count(Default::default()));
        let audio = crate::capture::AppAudio::start(&app, 48_000, count.clone());
        std::thread::sleep(Duration::from_secs(3));
        drop(audio);
        let samples = count.0.load(Ordering::Relaxed);
        eprintln!("muestras: {samples}; en primer plano: {:?}", foreground());
        assert!(samples > 48_000, "{samples}");
    }

    /// Con algo sonando, el audio del sistema llega (sin el de este proceso).
    /// `cargo test -p signalframe-platform -- --ignored system_audio`
    #[test]
    #[ignore = "necesita un dispositivo de audio"]
    fn system_audio_delivers_samples() {
        let count = Arc::new(Count(Default::default()));
        let options = StreamOptions {
            canvas: (1920.0, 1080.0),
            interval: MediaTime::new(1, 30),
            max_fps: 30,
            pixel_format: PIXEL_BGRA,
            audio_rate: Some(48_000),
            exact_display: false,
        };
        let stream = Stream::build(&StreamTarget::SystemAudio, options, count.clone()).expect("captura");
        stream.start();
        std::thread::sleep(Duration::from_secs(2));
        stream.stop();
        assert_eq!(stream.stopped_by_system(), None);
        eprintln!("muestras: {}", count.0.load(Ordering::Relaxed));
    }

    #[test]
    #[ignore = "necesita una pantalla"]
    fn display_capture_delivers_frames() {
        struct Frames(std::sync::atomic::AtomicUsize);
        impl SampleHandler for Frames {
            fn video(&self, sample: &SampleBuffer, _: Option<&HostClock>) {
                use crate::media::SampleBufferExt;
                assert!(sample.image().is_some());
                self.0.fetch_add(1, Ordering::Relaxed);
            }
            fn audio(&self, _: &SampleBuffer, _: Option<&HostClock>) {}
        }
        let frames = Arc::new(Frames(Default::default()));
        let id = crate::draw::main_display().expect("pantalla");
        let options = StreamOptions {
            canvas: (1920.0, 1080.0),
            interval: MediaTime::new(1, 30),
            max_fps: 30,
            pixel_format: PIXEL_BGRA,
            audio_rate: None,
            exact_display: true,
        };
        let stream = Stream::build(&StreamTarget::Display { id, cursor: true }, options, frames.clone()).expect("captura");
        stream.start();
        std::thread::sleep(Duration::from_secs(2));
        stream.stop();
        let n = frames.0.load(Ordering::Relaxed);
        eprintln!("frames: {n}");
        assert!(n > 0);
    }
}