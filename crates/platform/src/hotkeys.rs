//! Atajos de teclado que funcionan con cualquier aplicación en primer plano.
//!
//! Usa la entrada en bruto (`WM_INPUT` con `RIDEV_INPUTSINK`), no un gancho: el
//! juego recibe las teclas sin pasar por aquí, así que no añade latencia, y se
//! sabe cuándo se suelta una tecla (pulsar para hablar). La tecla también le
//! llega al juego.

use std::sync::Arc;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyNameTextW, MAPVK_VK_TO_VSC_EX, MapVirtualKeyW, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT, RIDEV_INPUTSINK, RIM_TYPEKEYBOARD,
    RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, RI_KEY_BREAK, WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT,
};
use windows::core::w;

/// Tecla con sus modificadores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    /// Código virtual de Windows.
    pub vk: u16,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

/// Atajo que se vigila.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch {
    pub keys: Keys,
    /// Vale aunque se tengan pulsados otros modificadores (pulsar para hablar
    /// mientras se corre con Mayús).
    pub loose: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyEvent {
    /// Se ha pulsado el atajo con ese índice.
    Pressed(usize),
    Released(usize),
    /// Aprendiendo: la combinación que se acaba de pulsar.
    Learned(Keys),
}

#[derive(Default)]
struct Shared {
    watched: Vec<Watch>,
    learning: bool,
}

/// Vigila los atajos. Su hilo vive lo que la app y duerme entre teclas.
pub struct Hotkeys {
    shared: Arc<parking_lot::Mutex<Shared>>,
}

impl Hotkeys {
    /// `on_event` se llama en el hilo de los atajos.
    pub fn start(on_event: impl Fn(HotkeyEvent) + Send + 'static) -> Self {
        let shared = Arc::<parking_lot::Mutex<Shared>>::default();
        let state = shared.clone();
        let spawned = std::thread::Builder::new()
            .name("signalframe-hotkeys".into())
            .spawn(move || run(&mut Tracker::default(), &state, &on_event));
        if let Err(e) = spawned {
            log::warn!("No se pudo crear el hilo de los atajos: {e}");
        }
        Self { shared }
    }

    pub fn set_watched(&self, watched: Vec<Watch>) {
        self.shared.lock().watched = watched;
    }

    /// Mientras aprende, la siguiente combinación se notifica y no se ejecuta.
    pub fn set_learning(&self, on: bool) {
        self.shared.lock().learning = on;
    }
}

fn is_modifier(vk: u16) -> bool {
    // Incluye las variantes izquierda y derecha (0xA0–0xA5).
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|m| m.0 == vk) || (0xA0..=0xA5).contains(&vk)
}

/// Teclas pulsadas y atajos en marcha.
#[derive(Default)]
struct Tracker {
    down: std::collections::HashSet<u16>,
    active: Vec<(usize, u16)>,
}

impl Tracker {
    /// `keys` lleva los modificadores del momento. `emit` recibe lo que toque avisar.
    fn key(&mut self, keys: Keys, pressed: bool, shared: &mut Shared, emit: &dyn Fn(HotkeyEvent)) {
        if !pressed {
            self.down.remove(&keys.vk);
            self.active.retain(|(ix, vk)| {
                if *vk == keys.vk {
                    emit(HotkeyEvent::Released(*ix));
                }
                *vk != keys.vk
            });
            return;
        }
        // Mantener una tecla la repite: sólo cuenta la primera vez.
        if is_modifier(keys.vk) || !self.down.insert(keys.vk) {
            return;
        }
        if std::mem::take(&mut shared.learning) {
            emit(HotkeyEvent::Learned(keys));
            return;
        }
        for (ix, watch) in shared.watched.iter().enumerate() {
            let w = watch.keys;
            let exact = w == keys;
            let loose = watch.loose
                && w.vk == keys.vk
                && (!w.ctrl || keys.ctrl)
                && (!w.alt || keys.alt)
                && (!w.shift || keys.shift)
                && (!w.win || keys.win);
            if exact || loose {
                self.active.push((ix, keys.vk));
                emit(HotkeyEvent::Pressed(ix));
            }
        }
    }
}

fn run(tracker: &mut Tracker, shared: &parking_lot::Mutex<Shared>, emit: &dyn Fn(HotkeyEvent)) {
    // SAFETY: ventana sólo de mensajes de una clase del sistema, creada y
    // atendida en este hilo; las estructuras llevan su tamaño.
    unsafe {
        let window = match CreateWindowExW(
            WINDOW_EX_STYLE(0), w!("STATIC"), w!("SignalFrame"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None,
        ) {
            Ok(window) => window,
            Err(e) => return log::warn!("Atajos de teclado: sin ventana de mensajes: {e}"),
        };
        // Página 1 (escritorio genérico), uso 6: teclados.
        let device = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: window };
        if let Err(e) = RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) {
            return log::warn!("Atajos de teclado: Windows no deja leer el teclado: {e}");
        }
        log::info!("Atajos de teclado: escuchando");
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None::<HWND>, 0, 0).as_bool() {
            if msg.message == WM_INPUT
                && let Some((vk, pressed)) = read_key(msg.lParam)
            {
                let held = |key: u16| GetAsyncKeyState(i32::from(key)) < 0;
                let keys = Keys {
                    vk,
                    ctrl: held(VK_CONTROL.0),
                    alt: held(VK_MENU.0),
                    shift: held(VK_SHIFT.0),
                    win: held(VK_LWIN.0) || held(VK_RWIN.0),
                };
                crate::from_system(|| tracker.key(keys, pressed, &mut shared.lock(), emit));
            }
            // DefWindowProc libera la entrada en bruto.
            DispatchMessageW(&msg);
        }
    }
}

/// Tecla y si se ha pulsado (o soltado) de un `WM_INPUT`.
fn read_key(lparam: LPARAM) -> Option<(u16, bool)> {
    let mut raw = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    // SAFETY: `raw` tiene el tamaño que se indica; sólo se lee la unión del
    // teclado cuando la cabecera dice que lo es.
    unsafe {
        let read = GetRawInputData(
            HRAWINPUT(lparam.0 as *mut _),
            RID_INPUT,
            Some((&raw mut raw).cast()),
            &mut size,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        if read == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD.0 {
            return None;
        }
        let key = raw.data.keyboard;
        // 0xFF: relleno de secuencias largas, no es una tecla.
        (key.VKey != 0xFF && key.VKey != 0).then_some((key.VKey, u32::from(key.Flags) & RI_KEY_BREAK == 0))
    }
}

/// Nombre de una tecla según la distribución del teclado.
pub fn key_name(vk: u16) -> String {
    // SAFETY: consultas de la distribución con un búfer local.
    let name = unsafe {
        let scan = MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC_EX);
        let extended = scan & 0xFF00 != 0 || matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x6F | 0x90);
        let lparam = (scan & 0xFF) << 16 | u32::from(extended) << 24;
        let mut buf = [0u16; 64];
        let len = if scan == 0 { 0 } else { GetKeyNameTextW(lparam as i32, &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    };
    match (name.is_empty(), vk) {
        (false, _) => name,
        // F13–F24: las de un Stream Deck o un teclado con macros.
        (true, 0x70..=0x87) => format!("F{}", vk - 0x6F),
        _ => format!("0x{vk:02X}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn hotkeys_fire_once_and_report_the_release() {
        let events = RefCell::new(Vec::new());
        let emit = |e| events.borrow_mut().push(e);
        let f9 = Keys { vk: 0x78, ..Keys::default() };
        let ctrl_f9 = Keys { ctrl: true, ..f9 };
        let v = Keys { vk: 0x56, ..Keys::default() };
        let mut shared = Shared {
            watched: vec![
                Watch { keys: f9, loose: false },
                Watch { keys: ctrl_f9, loose: false },
                Watch { keys: v, loose: true },
            ],
            learning: false,
        };
        let mut tracker = Tracker::default();
        // Mantenerla pulsada la repite: una sola vez.
        for _ in 0..3 {
            tracker.key(ctrl_f9, true, &mut shared, &emit);
        }
        tracker.key(f9, false, &mut shared, &emit);
        assert_eq!(events.take(), [HotkeyEvent::Pressed(1), HotkeyEvent::Released(1)]);
        // Pulsar para hablar, también corriendo con Mayús.
        tracker.key(Keys { shift: true, ..v }, true, &mut shared, &emit);
        tracker.key(v, false, &mut shared, &emit);
        assert_eq!(events.take(), [HotkeyEvent::Pressed(2), HotkeyEvent::Released(2)]);
        // Al aprender, ni un modificador suelto cuenta ni se ejecuta el atajo.
        shared.learning = true;
        tracker.key(Keys { vk: VK_CONTROL.0, ctrl: true, ..Keys::default() }, true, &mut shared, &emit);
        tracker.key(ctrl_f9, true, &mut shared, &emit);
        assert_eq!(events.take(), [HotkeyEvent::Learned(ctrl_f9)]);
        assert!(!shared.learning);
    }

    #[test]
    fn keys_have_a_name() {
        assert_eq!(key_name(0x78), "F9");
        assert!(!key_name(0x25).is_empty(), "flecha");
    }
}
