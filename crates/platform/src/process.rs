//! Información y ajustes del proceso: CPU, memoria, datos del sistema, hilos y
//! peticiones de energía.

use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{
    PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired, PowerRequestSystemRequired, PowerSetRequest,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetProcessTimes, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling,
    SetProcessInformation, SetThreadPriority, THREAD_PRIORITY, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_HIGHEST,
    THREAD_PRIORITY_NORMAL, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::System::Threading::POWER_REQUEST_CONTEXT_SIMPLE_STRING;
use windows::Win32::System::Threading::REASON_CONTEXT;

/// Ejecuta `work` en un hilo propio llamado `name` (con captura de pánicos).
/// Si el sistema no puede crear más hilos, lo ejecuta en el hilo actual para
/// no perder el cierre de sesiones nativas.
pub fn spawn_detached(name: &str, work: impl FnOnce() + Send + 'static) {
    let clean: String = name.chars().filter(|&c| c != '\0').collect();
    let slot = Arc::new(Mutex::new(Some(work)));
    let inner = slot.clone();
    let spawned = std::thread::Builder::new().name(clean).spawn(move || {
        crate::com::ensure();
        let work = inner.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(work) = work {
            crate::from_system(work);
        }
    });
    if let Err(e) = spawned {
        log::error!("No se pudo crear el hilo {name}: {e}; se ejecuta aquí");
        let work = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(work) = work {
            crate::from_system(work);
        }
    }
}

fn filetime_secs(t: FILETIME) -> f64 {
    (((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64) as f64 / 1e7
}

/// Segundos de CPU (usuario + sistema) que lleva consumidos el proceso.
pub fn cpu_time_secs() -> f64 {
    let (mut created, mut exited, mut kernel, mut user) =
        (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: pseudo-handle del proceso actual y salidas locales.
    if unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) }.is_err() {
        return 0.0;
    }
    filetime_secs(kernel) + filetime_secs(user)
}

/// Clase de prioridad de un hilo (la QoS de la versión de macOS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadQos {
    /// Plazos de cada frame o bloque de audio.
    UserInteractive,
    /// Trabajo que alguien espera (decodificar vídeo, enviar a la red).
    UserInitiated,
    /// Trabajo de fondo sin plazo estricto.
    Utility,
}

/// Fija la prioridad del hilo actual. Devuelve `false` si el sistema la rechaza.
pub fn set_thread_qos(qos: ThreadQos) -> bool {
    let priority: THREAD_PRIORITY = match qos {
        ThreadQos::UserInteractive => THREAD_PRIORITY_HIGHEST,
        ThreadQos::UserInitiated => THREAD_PRIORITY_ABOVE_NORMAL,
        ThreadQos::Utility => THREAD_PRIORITY_NORMAL,
    };
    let _ = THREAD_PRIORITY_TIME_CRITICAL;
    disable_power_throttling();
    // SAFETY: pseudo-handle del hilo actual.
    unsafe { SetThreadPriority(GetCurrentThread(), priority) }.is_ok()
}

/// Windows 11 frena (EcoQoS) los procesos en segundo plano: en directo la app
/// suele estar detrás del juego o del navegador y no puede perder frames.
fn disable_power_throttling() {
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| {
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        // SAFETY: estructura local con su tamaño exacto.
        unsafe {
            let _ = SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                (&raw const state).cast(),
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
        }
    });
}

/// Memoria privada del proceso («Memoria» del Administrador de tareas), en bytes.
pub fn phys_footprint() -> Option<u64> {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: estructura local con su tamaño indicado.
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(), size) }.ok()?;
    Some(counters.PrivateUsage as u64)
}

/// Los valores de `sysctl` que usaba la versión de macOS, con datos de Windows.
pub fn sysctl_string(name: &str) -> Option<String> {
    match name {
        "kern.osproductversion" => Some(crate::sys::os().version),
        "machdep.cpu.brand_string" => Some(crate::sys::cpu_name()),
        _ => None,
    }
}

/// Ver `sysctl_string`.
pub fn sysctl_u64(name: &str) -> Option<u64> {
    match name {
        "hw.memsize" => Some(crate::sys::memory().0),
        "hw.physicalcpu" => Some(crate::sys::cores().0 as u64),
        "hw.logicalcpu" => Some(crate::sys::cores().1 as u64),
        // Páginas libres de 4 KB.
        "vm.page_free_count" => Some(crate::sys::memory().1 / 4096),
        "hw.pagesize" => Some(4096),
        _ => None,
    }
}

/// Petición de energía: mientras viva, Windows no suspende el equipo (ni
/// apaga la pantalla con `keep_display`).
pub struct Activity {
    handle: HANDLE,
    display: bool,
}

// SAFETY: el handle de la petición no está ligado a un hilo.
unsafe impl Send for Activity {}

impl Activity {
    pub fn begin(keep_display: bool, reason: &str) -> Self {
        let mut text = crate::wide(reason);
        let context = REASON_CONTEXT {
            Version: 0,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: windows::Win32::System::Threading::REASON_CONTEXT_0 {
                SimpleReasonString: windows::core::PWSTR(text.as_mut_ptr()),
            },
        };
        // SAFETY: contexto local con un texto terminado en nulo que vive durante la llamada.
        let handle = unsafe { PowerCreateRequest(&context) }.unwrap_or_default();
        if !handle.is_invalid() {
            // SAFETY: handle válido recién creado.
            unsafe {
                let _ = PowerSetRequest(handle, PowerRequestSystemRequired);
                if keep_display {
                    let _ = PowerSetRequest(handle, PowerRequestDisplayRequired);
                }
            }
        }
        Self { handle, display: keep_display }
    }
}

impl Drop for Activity {
    fn drop(&mut self) {
        if self.handle.is_invalid() {
            return;
        }
        // SAFETY: handle propio; se cierra una vez.
        unsafe {
            let _ = PowerClearRequest(self.handle, PowerRequestSystemRequired);
            if self.display {
                let _ = PowerClearRequest(self.handle, PowerRequestDisplayRequired);
            }
            let _ = CloseHandle(self.handle);
        }
    }
}

/// ¿Hay un proceso con este nombre de ejecutable (`obs64.exe`)?
pub fn is_running(exe: &str) -> bool {
    count_running(exe) > 0
}

/// Procesos con este nombre de ejecutable (incluido el propio, si coincide).
pub fn count_running(exe: &str) -> usize {
    // SAFETY: instantánea de procesos recorrida con una estructura local de su
    // tamaño; el handle se cierra al acabar.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return 0 };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut count = 0;
        let mut ok = Process32FirstW(snapshot, &mut entry).is_ok();
        while ok {
            if crate::from_wide(&entry.szExeFile).eq_ignore_ascii_case(exe) {
                count += 1;
            }
            ok = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        count
    }
}

/// Conecta la salida estándar y de errores a la consola desde la que se lanzó
/// la app (una app de ventana no tiene consola propia).
pub fn attach_console() {
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle};
    let name = crate::wide("CONOUT$");
    // SAFETY: nombre terminado en nulo; el handle de la consola queda abierto
    // mientras viva el proceso (es la salida estándar).
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS).is_err() {
            return;
        }
        if let Ok(out) = CreateFileW(
            windows::core::PCWSTR(name.as_ptr()),
            (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
            FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) {
            let _ = SetStdHandle(STD_OUTPUT_HANDLE, out);
            let _ = SetStdHandle(STD_ERROR_HANDLE, out);
        }
    }
}

/// Atiende los mensajes de Windows del hilo actual hasta que se cierre la app.
pub fn run_message_loop() {
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage};
    crate::com::ensure();
    let mut msg = MSG::default();
    // SAFETY: bucle de mensajes estándar con una estructura local.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Identificador del proceso actual.
/// Si el proceso `pid` sigue en marcha.
pub fn is_alive(pid: u32) -> bool {
    use windows::Win32::Foundation::STILL_ACTIVE;
    use windows::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: el handle que devuelve OpenProcess es válido hasta que se cierra
    // aquí mismo, y el código de salida se escribe en una variable local.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut code = 0u32;
        let alive = GetExitCodeProcess(handle, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(handle);
        alive
    }
}

pub fn pid() -> u32 {
    std::process::id()
}
