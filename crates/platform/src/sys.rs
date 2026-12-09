//! Datos del sistema: versión de Windows, CPU, memoria, disco, idiomas y energía.

use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformation, GlobalMemoryStatusEx, MEMORYSTATUSEX, RelationProcessorCore,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
};
use windows::core::PCWSTR;

fn reg_string(path: &str, name: &str) -> Option<String> {
    let (path, name) = (crate::wide(path), crate::wide(name));
    let mut size = 0u32;
    // SAFETY: claves terminadas en nulo; primero se pide el tamaño y luego se
    // lee en un búfer de ese tamaño.
    unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(path.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, None, Some(&mut size))
            .ok()
            .ok()?;
        let mut buf = vec![0u16; (size as usize).div_ceil(2) + 1];
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(path.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
        Some(crate::from_wide(&buf))
    }
}

fn reg_dword(path: &str, name: &str) -> Option<u32> {
    let (path, name) = (crate::wide(path), crate::wide(name));
    let mut value = 0u32;
    let mut size = 4u32;
    // SAFETY: claves terminadas en nulo y salida local de 4 bytes.
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(path.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    Some(value)
}

/// Versión de Windows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OsInfo {
    /// «Windows 11 Home».
    pub name: String,
    /// «10.0.26100».
    pub version: String,
    /// «24H2».
    pub display_version: String,
    pub major: u32,
    pub minor: u32,
    pub build: u32,
}

const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

pub fn os() -> OsInfo {
    let build: u32 = reg_string(CURRENT_VERSION, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0);
    let major = reg_dword(CURRENT_VERSION, "CurrentMajorVersionNumber").unwrap_or(10);
    let minor = reg_dword(CURRENT_VERSION, "CurrentMinorVersionNumber").unwrap_or(0);
    let mut name = reg_string(CURRENT_VERSION, "ProductName").unwrap_or_else(|| "Windows".into());
    // El registro sigue diciendo «Windows 10» en Windows 11.
    if build >= 22000 {
        name = name.replace("Windows 10", "Windows 11");
    }
    OsInfo {
        name,
        version: format!("{major}.{minor}.{build}"),
        display_version: reg_string(CURRENT_VERSION, "DisplayVersion").unwrap_or_default(),
        major,
        minor,
        build,
    }
}

/// Nombre comercial de la CPU.
pub fn cpu_name() -> String {
    reg_string(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Núcleos físicos y lógicos.
pub fn cores() -> (u32, u32) {
    let logical = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1);
    let mut len = 0u32;
    // SAFETY: primero se pide el tamaño (sin búfer) y luego se rellena un
    // vector con sitio para él.
    let physical = unsafe {
        let _ = GetLogicalProcessorInformation(None, &mut len);
        let count = len as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
        let mut info = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); count];
        if count == 0 || GetLogicalProcessorInformation(Some(info.as_mut_ptr()), &mut len).is_err() {
            logical
        } else {
            info.iter().filter(|i| i.Relationship == RelationProcessorCore).count() as u32
        }
    };
    (physical.max(1), logical)
}

/// Memoria física total y disponible, en bytes.
pub fn memory() -> (u64, u64) {
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: estructura local con su tamaño indicado.
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return (0, 0);
    }
    (status.ullTotalPhys, status.ullAvailPhys)
}

/// Bytes libres para el usuario en el disco de `path`.
pub fn free_space(path: &std::path::Path) -> Option<u64> {
    let wide = crate::wide(&path.to_string_lossy());
    let mut free = 0u64;
    // SAFETY: ruta terminada en nulo y salida local.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// Idiomas preferidos del usuario («es-ES», «en-US»…), en orden.
pub fn preferred_languages() -> Vec<String> {
    let (mut count, mut len) = (0u32, 0u32);
    // SAFETY: primero se pide el tamaño y luego se rellena un búfer de ese tamaño.
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len).is_err() {
            return Vec::new();
        }
        let mut buf = vec![0u16; len as usize];
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len)
            .is_err()
        {
            return Vec::new();
        }
        buf.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

/// Estado de energía.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    /// Funciona con batería.
    pub on_battery: bool,
    /// El ahorro de batería (o de energía) está activado.
    pub saver: bool,
}

pub fn power() -> Power {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: estructura local.
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        return Power::default();
    }
    Power { on_battery: status.ACLineStatus == 0, saver: status.SystemStatusFlag & 1 != 0 }
}
