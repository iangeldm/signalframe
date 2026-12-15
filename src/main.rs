// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! SignalFrame: alternativa nativa a OBS para Windows. Todo el código `unsafe` (FFI con
//! las APIs del sistema) vive en `crates/platform`, tras APIs seguras.
#![forbid(unsafe_code)]
// Sin ventana de consola al abrir la app (en depuración se conserva para ver el registro).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod config;
mod engine;
mod logging;
mod oauth;
mod obs_import;
mod selftest;
mod twitch;
mod update;
mod youtube;
mod ui;

fn main() {
    logging::init();
    let os = platform::sys::os();
    log::info!(
        "SignalFrame {} · {} {} ({}) · {}",
        env!("CARGO_PKG_VERSION"),
        os.name,
        os.display_version,
        os.version,
        platform::sys::cpu_name(),
    );
    let args: Vec<String> = std::env::args().collect();
    if flag(&args, update::FINISH_FLAG) {
        let code = update::finish(&args);
        logging::flush();
        std::process::exit(code);
    }
    if flag(&args, "--import-obs") || flag(&args, "--selftest") {
        // Los modos de línea de comandos escriben en la consola desde la que se lanzan.
        platform::process::attach_console();
    }
    if flag(&args, "--import-obs") {
        std::process::exit(obs_import::cli(&args));
    }
    if flag(&args, "--selftest") {
        // La prueba corre en un hilo; el principal atiende los mensajes de Windows
        // como en la app real (las fuentes de navegador los necesitan).
        std::thread::spawn(move || std::process::exit(selftest::run(&args)));
        platform::process::run_message_loop();
        return;
    }
    ui::run();
}

/// ¿Está la opción `name` entre los argumentos?
fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

/// El valor de la opción `name` (el argumento que la sigue).
fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}
