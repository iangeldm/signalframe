// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Capa segura sobre las APIs de Windows que usa SignalFrame.
//!
//! Todo el código `unsafe` del proyecto vive en este crate: Direct3D 11, DXGI,
//! Direct2D, DirectWrite, WIC, Media Foundation, WASAPI, Windows.Graphics.Capture
//! y Win32. La aplicación (`signalframe`) declara `#![forbid(unsafe_code)]` y sólo
//! usa estas APIs.
//!
//! Para que el motor conserve su lógica y su estructura, los tipos públicos
//! mantienen los nombres y la forma de los de la versión de macOS (`CMTime`,
//! `CMSampleBuffer`, `PixelBuffer`, `CGRect`…), pero son tipos propios de Rust
//! respaldados por las APIs de Windows.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod aac;
pub mod av;
pub mod capture;
mod capture_win;
pub mod cf;
pub mod cg;
pub mod ci;
pub mod cm;
pub mod com;
pub mod consts;
pub mod fs;
pub mod cv;
pub mod gfx;
pub mod input;
pub mod iokit;
mod mf_encoder;
mod mf_gpu;
pub mod nal;
pub mod net;
pub mod process;
pub mod shell;
pub mod sys;
pub mod text;
pub mod vision;
pub mod vt;
pub mod web;

/// Ejecuta código de Rust llamado desde el sistema (callbacks COM, hilos de
/// captura). Un pánico no puede atravesar marcos de C: si ocurre, el hook ya lo
/// ha registrado en disco y se devuelve el valor de reserva sin tumbar la emisión.
pub(crate) fn from_system_or<R>(default: R, f: impl FnOnce() -> R) -> R {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(_) => default,
    }
}

pub(crate) fn from_system(f: impl FnOnce()) {
    from_system_or((), f);
}

/// En macOS drenaba los objetos temporales de Objective-C. En Windows no hay
/// nada que drenar: se conserva para que el código que la usaba no cambie.
#[inline]
pub fn autoreleasepool<R>(f: impl FnOnce(&()) -> R) -> R {
    f(&())
}

/// Texto UTF-16 terminado en nulo para las APIs `W` de Win32.
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Texto UTF-16 (sin nulo final) como `String`.
pub(crate) fn from_wide(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}
