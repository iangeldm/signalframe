//! COM y Media Foundation: inicialización por hilo y por proceso.

use std::cell::Cell;
use std::sync::OnceLock;
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_FULL, MFStartup};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoIncrementMTAUsage, CoInitializeEx};

thread_local! {
    static COM_READY: Cell<bool> = const { Cell::new(false) };
}

/// Inicializa COM (MTA) en el hilo actual si aún no lo está. Si el hilo ya
/// tiene COM en otro modo (STA de la interfaz), se deja como está: las
/// interfaces que se usan aquí funcionan en ambos.
pub fn ensure() {
    // Las factorías (WIC, DirectWrite…) se guardan para todo el proceso: sin esto,
    // al terminar el último hilo MTA COM desaparece y usarlas de nuevo falla.
    static MTA: OnceLock<()> = OnceLock::new();
    MTA.get_or_init(|| {
        // SAFETY: sin argumentos; la referencia se mantiene hasta que acabe el proceso.
        let _ = unsafe { CoIncrementMTAUsage() };
    });
    COM_READY.with(|ready| {
        if ready.get() {
            return;
        }
        // SAFETY: sin argumentos reservados; el resultado sólo informa del modo.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        ready.set(true);
    });
}

/// Arranca Media Foundation una vez por proceso (no se apaga: vive lo que la app).
pub fn media_foundation() -> bool {
    static STARTED: OnceLock<bool> = OnceLock::new();
    *STARTED.get_or_init(|| {
        ensure();
        // SAFETY: versión de la cabecera y modo completo; se llama una sola vez.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.is_ok()
    }) && {
        ensure();
        true
    }
}
