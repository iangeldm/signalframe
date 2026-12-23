//! Exportar e importar el paquete `.sfpack` (Ajustes → General).

use super::format_bytes;
use super::main_view::MainView;
use crate::config::Config;
use crate::i18n::tr;
use crate::package::{self, Devices, Import, MIN_PASSWORD, Package, Summary};
use anyhow::Result;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Main = Entity<MainView>;

fn failed(title: &'static str, error: &anyhow::Error, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::error(format!("{error:#}")).title(title), cx);
}

fn hint(text: impl IntoElement, cx: &App) -> Div {
    div().text_xs().text_color(cx.theme().muted_foreground).child(text)
}

fn warning(text: impl IntoElement) -> Div {
    div().text_xs().text_color(super::palette::warn()).child(text)
}

fn password_input(placeholder: &'static str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(true))
}

/// La contraseña elegida (`None`: sin claves), o por qué no vale.
fn chosen_password(first: &str, second: &str) -> Result<Option<String>, &'static str> {
    if first.is_empty() && second.is_empty() {
        return Ok(None);
    }
    if first.chars().count() < MIN_PASSWORD {
        return Err(tr("La contraseña necesita al menos 8 caracteres.", "The password needs at least 8 characters."));
    }
    if first != second {
        return Err(tr("Las contraseñas no coinciden.", "The passwords don't match."));
    }
    Ok(Some(first.to_string()))
}

/// Pide la contraseña y la carpeta, y guarda el paquete.
pub fn export(main: Main, window: &mut Window, cx: &mut App) {
    let first = password_input(tr("Contraseña (opcional)", "Password (optional)"), window, cx);
    let second = password_input(tr("Repite la contraseña", "Repeat the password"), window, cx);
    let focus = first.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let (a, b) = (first.read(cx).value(), second.read(cx).value());
        let choice = chosen_password(&a, &b);
        let note = match &choice {
            Ok(Some(_)) => hint(
                tr(
                    "Van también las claves de emisión y las sesiones. Sin la contraseña no se puede abrir: no se puede recuperar.",
                    "Stream keys and sessions are included. It can't be opened without the password, which can't be recovered.",
                ),
                cx,
            ),
            Ok(None) => warning(tr(
                "Sin contraseña no van las claves ni las sesiones. Las direcciones de los navegadores sí, y las de alertas suelen llevar un token: no compartas el paquete.",
                "Without a password, keys and sessions are left out. Browser source addresses are included, and alert ones often carry a token: don't share the package.",
            )),
            Err(problem) => warning(*problem),
        };
        let (main, first, second) = (main.clone(), first.clone(), second.clone());
        dialog
            .title(tr("Exportar todo", "Export everything"))
            .w(px(460.))
            .child(
                v_flex()
                    .gap_3()
                    .child(div().text_sm().child(tr(
                        "Un archivo con los ajustes, escenas, atajos, filtros, imágenes, vídeos y sonidos.",
                        "One file with your settings, scenes, hotkeys, filters, images, videos and sounds.",
                    )))
                    .child(Input::new(&first).mask_toggle())
                    .child(Input::new(&second).mask_toggle())
                    .child(note),
            )
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|b: Button| b.label(tr("Cancelar", "Cancel"))))
                    .child(DialogAction::new().child(
                        Button::new("package-export").primary().label(tr("Elegir carpeta…", "Choose folder…")),
                    )),
            )
            .on_ok(move |_, window, cx| {
                let Ok(password) = chosen_password(&first.read(cx).value(), &second.read(cx).value()) else { return false };
                save(main.clone(), password, window, cx);
                true
            })
    });
    // Después de abrir: el diálogo se queda el foco al aparecer.
    focus.update(cx, |state, cx| state.focus(window, cx));
}

fn save(main: Main, password: Option<String>, window: &mut Window, cx: &mut App) {
    let dir = super::pick_path(cx, true, tr("Guardar aquí", "Save here"));
    let config = main.read(cx).config.clone();
    window
        .spawn(cx, async move |cx| {
            let Some(dir) = dir.await else { return };
            cx.update(|window, cx| {
                let text = tr("Puedes seguir usando SignalFrame.", "You can keep using SignalFrame.");
                window.push_notification(Notification::info(text).title(tr("Exportando…", "Exporting…")), cx);
            })
            .ok();
            let name = format!("SignalFrame-{}.{}", chrono::Local::now().format("%Y%m%d-%H%M%S"), package::EXTENSION);
            let path = dir.join(name);
            let target = path.clone();
            let result = cx
                .background_spawn(async move { package::export(&config, password.as_deref(), &Devices::connected(), &target) })
                .await;
            cx.update(|window, cx| match result {
                Ok(done) => {
                    let text = trf!(
                        "{} · {} archivos · {}",
                        "{} · {} files · {}",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        done.files,
                        format_bytes(done.bytes)
                    );
                    let saved = Notification::success(text).title(tr("Paquete guardado", "Package saved"));
                    window.push_notification(saved.on_click(move |_, _, cx| cx.reveal_path(&path)), cx);
                    report(tr("Revisa el paquete", "Check the package"), done.notes, window, cx);
                }
                Err(e) => failed(tr("No se pudo exportar", "Couldn't export"), &e, window, cx),
            })
            .ok();
        })
        .detach();
}

/// Lista de avisos, si hay alguno.
fn report(title: &'static str, notes: Vec<String>, window: &mut Window, cx: &mut App) {
    if notes.is_empty() {
        return;
    }
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(title)
            .w(px(480.))
            .child(
                v_flex()
                    .id("package-notes")
                    .max_h(px(320.))
                    .overflow_y_scroll()
                    .gap_2()
                    .children(notes.iter().map(|note| h_flex().items_start().gap_2().text_sm().child("•").child(div().flex_1().min_w_0().child(note.clone())))),
            )
            .footer(DialogFooter::new().child(DialogAction::new().child(Button::new("package-notes-ok").primary().label(tr("Entendido", "Got it")))))
    });
}

/// Pide un paquete y lo aplica tras enseñar lo que trae.
pub fn import(main: Main, window: &mut Window, cx: &mut App) {
    let file = super::pick_path(cx, false, tr("Importar", "Import"));
    window
        .spawn(cx, async move |cx| {
            let Some(path) = file.await else { return };
            let target = path.clone();
            let opened = cx.background_spawn(async move { Package::open(&target).map(|p| (p.locked, p.created)) }).await;
            cx.update(|window, cx| match opened {
                Ok((true, created)) => ask_password(main, path, created, None, window, cx),
                Ok((false, created)) => read(main, path, created, String::new(), window, cx),
                Err(e) => failed(tr("No se pudo abrir el paquete", "Couldn't open the package"), &e, window, cx),
            })
            .ok();
        })
        .detach();
}

fn ask_password(main: Main, path: PathBuf, created: String, problem: Option<String>, window: &mut Window, cx: &mut App) {
    let input = password_input(tr("Contraseña del paquete", "Package password"), window, cx);
    let focus = input.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let (main, path, created, field) = (main.clone(), path.clone(), created.clone(), input.clone());
        dialog
            .title(tr("Paquete con contraseña", "Password-protected package"))
            .w(px(420.))
            .child(
                v_flex().gap_2().child(Input::new(&input).mask_toggle()).children(problem.clone().map(warning)),
            )
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|b: Button| b.label(tr("Cancelar", "Cancel"))))
                    .child(DialogAction::new().child(Button::new("package-unlock").primary().label(tr("Abrir", "Open")))),
            )
            .on_ok(move |_, window, cx| {
                let password = field.read(cx).value().to_string();
                if password.is_empty() {
                    return false;
                }
                read(main.clone(), path.clone(), created.clone(), password, window, cx);
                true
            })
    });
    focus.update(cx, |state, cx| state.focus(window, cx));
}

fn read(main: Main, path: PathBuf, created: String, password: String, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let (target, locked) = (path.clone(), !password.is_empty());
            let loaded = cx
                .background_spawn(async move {
                    let mut import = Package::open(&target)?.read(&password)?;
                    let summary = import.summary();
                    anyhow::Ok((import, summary))
                })
                .await;
            cx.update(|window, cx| match loaded {
                Ok((import, summary)) => confirm(main, import, summary, created, window, cx),
                Err(e) if locked => ask_password(main, path, created, Some(format!("{e:#}")), window, cx),
                Err(e) => failed(tr("No se pudo abrir el paquete", "Couldn't open the package"), &e, window, cx),
            })
            .ok();
        })
        .detach();
}

/// «3 escenas, 12 fuentes…», una línea por cosa.
fn summary_lines(summary: &Summary) -> Vec<String> {
    let mut lines = vec![
        trf!("{} escenas con {} fuentes", "{} scenes with {} sources", summary.scenes, summary.sources),
        trf!("{} destinos y {} sonidos", "{} destinations and {} sounds", summary.destinations, summary.sounds),
    ];
    if summary.files > 0 {
        lines.push(trf!("{} imágenes, vídeos o sonidos dentro", "{} images, videos or sounds inside", summary.files));
    }
    lines
}

fn confirm(main: Main, import: Import, summary: Summary, created: String, window: &mut Window, cx: &mut App) {
    // El diálogo se vuelve a construir en cada frame; el paquete sólo se usa una vez.
    let import = Rc::new(RefCell::new(Some(import)));
    window.open_dialog(cx, move |dialog, _, cx| {
        let (main, import) = (main.clone(), import.clone());
        let shown = summary.sites.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
        let more = summary.sites.len().saturating_sub(6);
        let sites = if more > 0 { trf!("{shown} y {more} más", "{shown} and {more} more") } else { shown };
        dialog
            .title(tr("¿Importar este paquete?", "Import this package?"))
            .w(px(480.))
            .child(
                v_flex()
                    .gap_3()
                    .child(hint(trf!("Creado el {created}", "Created on {created}"), cx))
                    .child(v_flex().gap_1().text_sm().children(summary_lines(&summary)))
                    .when(!summary.sites.is_empty(), |el| {
                        el.child(warning(trf!("Abrirá estas páginas: {sites}", "It will open these sites: {sites}")))
                    })
                    .when(summary.pages > 0, |el| {
                        el.child(warning(trf!(
                            "Trae {} páginas web propias, que pueden ejecutar código. Sigue sólo si el paquete es tuyo o de alguien de confianza.",
                            "It brings {} web pages of its own, which can run code. Only continue if the package is yours or from someone you trust.",
                            summary.pages
                        )))
                    })
                    .child(hint(
                        tr(
                            "Sustituye tu configuración actual. Antes se guarda una copia. Si ya tienes cuentas conectadas, se quedan.",
                            "Replaces your current settings. A copy is saved first. Accounts you already connected stay.",
                        ),
                        cx,
                    )),
            )
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|b: Button| b.label(tr("Cancelar", "Cancel"))))
                    .child(DialogAction::new().child(Button::new("package-import").primary().label(tr("Importar", "Import")))),
            )
            .on_ok(move |_, window, cx| {
                if let Some(import) = import.borrow_mut().take() {
                    install(main.clone(), import, window, cx);
                }
                true
            })
    });
}

fn install(main: Main, import: Import, window: &mut Window, cx: &mut App) {
    let base = main.read(cx).config.clone();
    let dir = Config::path().with_file_name("imported");
    window
        .spawn(cx, async move |cx| {
            let ready = cx.background_spawn(async move { import.install(&dir, &base, &Devices::connected()) }).await;
            cx.update(|window, cx| {
                let applied = ready.and_then(|(config, notes)| {
                    main.update(cx, |m, cx| m.swap_config(config, true, window, cx))?;
                    Ok(notes)
                });
                match applied {
                    Ok(notes) => {
                        // Los campos de Ajustes muestran lo anterior: se cierra.
                        window.close_all_dialogs(cx);
                        let text = tr("Escenas, ajustes y archivos están en su sitio.", "Scenes, settings and files are in place.");
                        window.push_notification(Notification::success(text).title(tr("Paquete importado", "Package imported")), cx);
                        report(tr("Falta revisar", "Still to check"), notes, window, cx);
                    }
                    Err(e) => failed(tr("No se pudo importar", "Couldn't import"), &e, window, cx),
                }
            })
            .ok();
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn the_password_is_optional_but_never_weak_or_mistyped() {
        assert_eq!(chosen_password("", ""), Ok(None));
        assert_eq!(chosen_password("contraseña", "contraseña"), Ok(Some("contraseña".into())));
        assert!(chosen_password("corta", "corta").is_err());
        assert!(chosen_password("contraseña", "contrasena").is_err());
        assert!(chosen_password("", "contraseña").is_err());
    }
}
