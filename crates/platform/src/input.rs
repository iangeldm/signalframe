//! Botones extra del ratón capturados en todo el sistema, también con la app en
//! segundo plano (en directo se está en el editor o en el navegador).
//!
//! Un gancho de ratón de bajo nivel (`WH_MOUSE_LL`) se queda con las
//! pulsaciones de los botones asignados: si sólo escuchara, el navegador también
//! iría atrás o adelante. En Windows no hace falta ningún permiso.
//!
//! Numeración (la de macOS, que guarda la configuración): 2 = central (rueda),
//! 3 = lateral trasero (X1), 4 = lateral delantero (X2).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, MSG, MSLLHOOKSTRUCT, SetWindowsHookExW, TranslateMessage,
    WH_MOUSE_LL, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

/// Primer botón que se puede asignar (la rueda). Los anteriores son los principales.
pub const FIRST_EXTRA_BUTTON: i64 = 2;

/// Captura de los botones extra del ratón. El hilo del gancho vive lo que la
/// app: sin botones asignados (ni aprendiendo) deja pasar todas las pulsaciones.
pub struct MouseButtonHook {
    buttons: Arc<AtomicU64>,
    learning: Arc<AtomicBool>,
}

struct State {
    buttons: Arc<AtomicU64>,
    learning: Arc<AtomicBool>,
    on_press: Box<dyn Fn(i64) + Send + Sync>,
}

impl State {
    fn captures(&self, button: i64) -> bool {
        (FIRST_EXTRA_BUTTON..64).contains(&button)
            && (self.learning.load(Ordering::Relaxed) || self.buttons.load(Ordering::Relaxed) & 1 << button != 0)
    }
}

/// El gancho es global del proceso: una sola captura a la vez.
static STATE: OnceLock<parking_lot::RwLock<Option<Arc<State>>>> = OnceLock::new();

fn state() -> Option<Arc<State>> {
    STATE.get()?.read().clone()
}

impl MouseButtonHook {
    /// `on_press` recibe el número de botón de cada pulsación capturada, en el
    /// hilo del gancho: debe volver enseguida o Windows quita el gancho.
    pub fn start(on_press: impl Fn(i64) + Send + 'static) -> Self {
        let buttons = Arc::new(AtomicU64::new(0));
        let learning = Arc::new(AtomicBool::new(false));
        let on_press = std::sync::Mutex::new(on_press);
        let shared = Arc::new(State {
            buttons: buttons.clone(),
            learning: learning.clone(),
            on_press: Box::new(move |b| (on_press.lock().unwrap_or_else(|e| e.into_inner()))(b)),
        });
        *STATE.get_or_init(Default::default).write() = Some(shared);
        let spawned = std::thread::Builder::new().name("signalframe-mouse".into()).spawn(run);
        if let Err(e) = spawned {
            log::warn!("No se pudo crear el hilo del ratón: {e}");
        }
        Self { buttons, learning }
    }

    /// Botones que se capturan. Los principales y los que no caben en la
    /// máscara se ignoran.
    pub fn set_buttons(&self, buttons: impl IntoIterator<Item = i64>) {
        let mask = buttons
            .into_iter()
            .filter(|b| (FIRST_EXTRA_BUTTON..64).contains(b))
            .fold(0u64, |mask, b| mask | 1 << b);
        self.buttons.store(mask, Ordering::Relaxed);
    }

    /// Mientras aprende, cualquier botón extra se captura y se notifica.
    pub fn set_learning(&self, on: bool) {
        self.learning.store(on, Ordering::Relaxed);
    }
}

fn run() {
    // SAFETY: gancho global con una retrollamada `extern "system"` válida
    // durante todo el proceso; el bucle de mensajes del hilo lo atiende.
    unsafe {
        let hook = match SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0) {
            Ok(hook) => hook,
            Err(e) => {
                log::warn!("Botones del ratón: no se pudo instalar el gancho: {e}");
                HOOK_FAILED.store(true, Ordering::Relaxed);
                return;
            }
        };
        log::info!("Botones del ratón: capturando");
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(hook);
    }
}

/// Número de botón (numeración de macOS) de un mensaje de ratón.
fn button_of(message: u32, data: u32) -> Option<(i64, bool)> {
    let x = (data >> 16) & 0xffff;
    match message {
        WM_MBUTTONDOWN => Some((2, true)),
        WM_MBUTTONUP => Some((2, false)),
        WM_XBUTTONDOWN => Some((if x == 1 { 3 } else { 4 }, true)),
        WM_XBUTTONUP => Some((if x == 1 { 3 } else { 4 }, false)),
        _ => None,
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let pass = || {
        // SAFETY: se pasa el evento tal cual al siguiente gancho.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    };
    if code != HC_ACTION as i32 {
        return pass();
    }
    // SAFETY: con HC_ACTION, `lparam` apunta a un MSLLHOOKSTRUCT válido durante la llamada.
    let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
    let swallow = crate::from_system_or(false, || {
        let Some((button, down)) = button_of(wparam.0 as u32, info.mouseData) else { return false };
        let Some(state) = state() else { return false };
        if !state.captures(button) {
            return false;
        }
        if down {
            (state.on_press)(button);
        }
        // Ni la pulsación ni su soltar llegan a otras apps.
        true
    });
    if swallow { LRESULT(1) } else { pass() }
}

/// Windows no dejó instalar el gancho (no hace falta permiso, pero puede fallar).
static HOOK_FAILED: AtomicBool = AtomicBool::new(false);

/// En Windows el gancho no necesita permisos: `false` sólo si no se pudo
/// instalar (la interfaz pide reiniciar).
pub fn has_permission() -> bool {
    !HOOK_FAILED.load(Ordering::Relaxed)
}
