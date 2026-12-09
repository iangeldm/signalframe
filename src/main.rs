// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Midulive: alternativa nativa a OBS para Windows. Todo el código `unsafe` (FFI con
//! las APIs del sistema) vive en `crates/platform`, tras APIs seguras.
#![forbid(unsafe_code)]
// Sin ventana de consola al abrir la app (en depuración se conserva para ver el registro).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod config;
mod engine;
mod logging;
mod obs_import;
mod selftest;
mod twitch;
mod youtube;
mod ui;

fn main() {
    logging::init();
    let os = platform::sys::os();
    log::info!(
        "Midulive {} · {} {} ({}) · {}",
        env!("CARGO_PKG_VERSION"),
        os.name,
        os.display_version,
        os.version,
        platform::sys::cpu_name(),
    );
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--import-obs" || a == "--selftest") {
        // Los modos de línea de comandos escriben en la consola desde la que se lanzan.
        platform::process::attach_console();
    }
    if args.iter().any(|a| a == "--import-obs") {
        std::process::exit(obs_import::cli(&args));
    }
    if args.iter().any(|a| a == "--selftest") {
        // La prueba corre en un hilo; el principal atiende los mensajes de Windows
        // como en la app real (las fuentes de navegador los necesitan).
        std::thread::spawn(move || std::process::exit(selftest::run(&args)));
        platform::process::run_message_loop();
        return;
    }
    ui::run();
}