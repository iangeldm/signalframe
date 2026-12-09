//! Abrir enlaces, páginas de Configuración y otras aplicaciones.

use std::path::{Path, PathBuf};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

/// Abre `url` con la aplicación predeterminada (`https:`, `ms-settings:`…).
pub fn open_url(url: &str) -> bool {
    crate::com::ensure();
    let (verb, target) = (crate::wide("open"), crate::wide(url));
    // SAFETY: cadenas terminadas en nulo que viven durante la llamada.
    let result = unsafe { ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(target.as_ptr()), None, None, SW_SHOWNORMAL) };
    result.0 as isize > 32
}

/// Ejecutable de una aplicación instalada por usuario o para todos, si existe.
/// `relative` es la ruta dentro de `%LOCALAPPDATA%` o de `Program Files`.
pub fn find_app(relative: &[&str]) -> Option<PathBuf> {
    let roots = ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"];
    roots
        .iter()
        .filter_map(|var| std::env::var_os(var).map(PathBuf::from))
        .flat_map(|root| relative.iter().map(move |rel| root.join(rel)))
        .find(|path| path.is_file())
}

/// Lanza `exe` con `args` sin esperar a que termine.
pub fn launch(exe: &Path, args: &[&str]) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    std::process::Command::new(exe).args(args).creation_flags(DETACHED_PROCESS).spawn().map(drop)
}
