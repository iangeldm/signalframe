// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Barra superior.

use super::*;
use gpui_kit::component::Selectable as _;

pub(super) struct TopBar {
    pub(super) main: Entity<MainView>,
    pub(super) _subs: [Subscription; 3],
}

impl TopBar {
    pub(super) fn new(main: Entity<MainView>, cx: &mut Context<Self>) -> Self {
        let (live, updater) = main.read_with(cx, |m, _| (m.live_signal.clone(), m.updater.clone()));
        let _subs = [
            cx.observe(&main, |_, _, cx| cx.notify()),
            cx.observe(&live, |_, _, cx| cx.notify()),
            cx.observe(&updater, |_, _, cx| cx.notify()),
        ];
        Self { main, _subs }
    }
}

/// Fuente de iconos de Windows con los glifos de los botones de ventana:
/// «Segoe Fluent Icons» desde Windows 11 y «Segoe MDL2 Assets» en Windows 10.
fn caption_font() -> &'static str {
    static FONT: std::sync::LazyLock<&'static str> = std::sync::LazyLock::new(|| {
        let version = ::platform::sys::os().version;
        let build: u32 = version.rsplit('.').next().and_then(|b| b.parse().ok()).unwrap_or(0);
        if build >= 22000 { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" }
    });
    *FONT
}

/// Minimizar, maximizar/restaurar y cerrar, con las medidas de Windows (46 px de
/// ancho, toda la altura de la barra). No llevan `on_click`: al marcar su zona,
/// Windows los trata como los suyos (incluido el menú de acoplar de Windows 11).
pub fn caption_buttons(maximized: bool, foreground: Hsla) -> Div {
    let button = |id: &'static str, glyph: &'static str, area: WindowControlArea| {
        let close = area == WindowControlArea::Close;
        h_flex()
            .id(id)
            .w(px(46.))
            .h_full()
            .flex_none()
            .justify_center()
            .font_family(caption_font())
            .text_size(px(10.))
            .text_color(foreground)
            .hover(move |s| {
                if close { s.bg(rgb(0xC42B1C)).text_color(gpui_kit::white()) } else { s.bg(palette::row_hover()) }
            })
            .window_control_area(area)
            .child(glyph)
    };
    h_flex()
        .flex_none()
        .h_full()
        .child(button("window-minimize", "\u{e921}", WindowControlArea::Min))
        .child(button("window-maximize", if maximized { "\u{e923}" } else { "\u{e922}" }, WindowControlArea::Max))
        .child(button("window-close", "\u{e8bb}", WindowControlArea::Close))
}

impl Render for TopBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = self.main.clone();
        let m = main.read(cx);
        let theme = cx.theme();
        let (cw, ch) = m.canvas();
        let stats = &m.stats;
        let badge = |label: String, color: Hsla| {
            h_flex()
                .gap_1p5()
                .px_2()
                .h(px(22.))
                .rounded(px(11.))
                .bg(color.opacity(0.16))
                .text_color(color)
                .text_xs()
                .font_semibold()
                .child(div().size(px(7.)).rounded_full().bg(color))
                .child(label)
        };
        h_flex()
            .id("title-bar")
            .w_full()
            .h(px(TOP_HEIGHT))
            .flex_none()
            .pl_2()
            .bg(theme.title_bar)
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    // En Windows no hay barra de menús global: el menú de la app va aquí.
                    .child(div().id("app-menu-area").child(
                        Button::new("app-menu").ghost().small().label("SignalFrame").font_bold().dropdown_menu(|menu, _, _| {
                            menu.menu(tr("Acerca de SignalFrame", "About SignalFrame"), Box::new(super::super::ShowAbout))
                                .separator()
                                .menu(tr("Ajustes…", "Settings…"), Box::new(super::super::OpenSettings))
                                .separator()
                                .menu(tr("Deshacer", "Undo"), Box::new(super::super::Undo))
                                .menu(tr("Rehacer", "Redo"), Box::new(super::super::Redo))
                                .menu(tr("Copiar escena o fuente", "Copy Scene or Source"), Box::new(super::super::CopyItem))
                                .menu(tr("Pegar", "Paste"), Box::new(super::super::PasteItem))
                                .separator()
                                .menu(tr("Iniciar / detener transmisión", "Start / Stop Streaming"), Box::new(super::super::ToggleStream))
                                .menu(tr("Iniciar / detener grabación", "Start / Stop Recording"), Box::new(super::super::ToggleRecord))
                                .menu(tr("Mostrar / ocultar panel de chat", "Show / Hide Chat Panel"), Box::new(super::super::ToggleChatPanel))
                                .separator()
                                .menu(tr("Salir de SignalFrame", "Quit SignalFrame"), Box::new(super::super::Quit))
                        }),
                    )),
            )
            // Todo el hueco central arrastra la ventana (doble clic: maximizar). No
            // hay ningún control encima, así que no se roban clics.
            .child(
                h_flex()
                    .id("title-drag")
                    .flex_1()
                    .min_w(px(80.))
                    .h_full()
                    .gap_2()
                    .pl_2()
                    .window_control_area(WindowControlArea::Drag)
                    .child(div().text_color(theme.muted_foreground).text_xs().child("/"))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(m.config.active_scene().name.clone()),
                    ),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .pr_2()
                    .children(super::super::update::button(&m.updater, cx))
                    .children(super::super::viewers::summary(m.viewers_shown(cx), cx))
                    .when(stats.streaming, |el| {
                        el.child(badge(trf!("EN VIVO  {}", "LIVE  {}", format_clock(stats.stream_secs)), palette::live()))
                    })
                    .when(stats.recording, |el| {
                        let time = format_clock(stats.record_secs);
                        el.child(if stats.record_paused {
                            badge(trf!("REC EN PAUSA  {}", "REC PAUSED  {}", time), palette::warn())
                        } else {
                            badge(format!("REC  {time}"), palette::live())
                        })
                    })
                    .map(|el| {
                        if !m.has_vertical() {
                            return el.child(
                                div().text_xs().text_color(theme.muted_foreground).child(format!("{cw}×{ch}")),
                            );
                        }
                        // Con dos lienzos: qué lienzos se ven en el preview (uno o los dos, nunca ninguno).
                        let shown = m.shown_canvases();
                        let segment = |canvas: Canvas| {
                            let (id, icon) = match canvas {
                                Canvas::Main => ("canvas-main", AppIcon::Monitor),
                                Canvas::Vertical => ("canvas-vertical", AppIcon::Smartphone),
                            };
                            let on_ = shown.contains(&canvas);
                            let last = on_ && shown.len() == 1;
                            let name = canvas.label().to_lowercase();
                            let tip: SharedString = if last {
                                tr("Siempre se ve al menos un lienzo", "At least one canvas is always shown").into()
                            } else if on_ {
                                trf!("Ocultar el lienzo {name} del preview", "Hide the {name} canvas from the preview").into()
                            } else {
                                trf!("Ver también el lienzo {name} en el preview", "Also show the {name} canvas in the preview")
                                    .into()
                            };
                            h_flex()
                                .id(id)
                                .h(px(22.))
                                .px_2p5()
                                .gap_1p5()
                                .rounded(px(5.))
                                .text_xs()
                                .font_medium()
                                .map(|el| {
                                    if on_ {
                                        el.bg(palette::row_selected()).text_color(palette::on_selected()).font_semibold()
                                    } else {
                                        el.text_color(theme.muted_foreground)
                                            .hover(|s| s.bg(theme.secondary_hover).text_color(theme.foreground))
                                    }
                                })
                                .when(!last, |el| el.cursor_pointer())
                                .child(icon.icon().small())
                                .child(canvas.label())
                                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                                .on_click(on(&main, move |m, _: &ClickEvent, _, cx| m.toggle_canvas_shown(canvas, cx)))
                        };
                        el.child(
                            h_flex()
                                .id("canvas-toggle")
                                .flex_none()
                                .p(px(2.))
                                .gap(px(2.))
                                .rounded(px(7.))
                                .bg(theme.muted)
                                .border_1()
                                .border_color(theme.border)
                                .children(Canvas::ALL.map(segment)),
                        )
                    })
                    .when(!m.config.vertical.enabled, |el| {
                        el.child(
                            Button::new("vertical-preview")
                                .debug_selector(|| "vertical-preview".into())
                                .ghost()
                                .small()
                                .icon(AppIcon::Smartphone.icon())
                                .selected(m.vertical_preview)
                                .tooltip(if m.vertical_preview {
                                    tr("Dejar de ver el lienzo vertical", "Stop previewing the vertical canvas")
                                } else {
                                    tr(
                                        "Ver cómo queda en vertical, sin emitirlo",
                                        "Preview it vertically, without streaming it",
                                    )
                                })
                                .on_click(on(&main, |m, _: &ClickEvent, _, cx| m.toggle_vertical_preview(cx))),
                        )
                    })
                    .when(m.has_chat_accounts(), |el| {
                        el.child(
                            super::super::live_panel::toggle_button(m.config.ui.twitch_panel)
                                .on_click(on(&main, |m, _: &ClickEvent, _, cx| m.toggle_chat_panel(cx))),
                        )
                    })
                    .child(
                        h_flex()
                            .id("undo-redo")
                            .child(
                                Button::new("undo")
                                    .ghost()
                                    .small()
                                    .icon(lucide("undo-2"))
                                    .tooltip(tr("Deshacer (Ctrl+Z)", "Undo (Ctrl+Z)"))
                                    .disabled(!m.can_undo())
                                    .on_click(on(&main, |m, _: &ClickEvent, _, cx| m.undo(cx))),
                            )
                            .child(
                                Button::new("redo")
                                    .ghost()
                                    .small()
                                    .icon(lucide("redo-2"))
                                    .tooltip(tr("Rehacer (Ctrl+Mayús+Z)", "Redo (Ctrl+Shift+Z)"))
                                    .disabled(!m.can_redo())
                                    .on_click(on(&main, |m, _: &ClickEvent, _, cx| m.redo(cx))),
                            ),
                    )
                    .child(
                        Button::new("open-settings")
                            .ghost()
                            .small()
                            .icon(IconName::Settings)
                            .tooltip(tr("Ajustes (Ctrl+,)", "Settings (Ctrl+,)"))
                            .on_click(on(&main, |m, _: &ClickEvent, window, cx| settings::open(m, window, cx))),
                    ),
            )
            .child(caption_buttons(window.is_maximized(), cx.theme().foreground))
    }
}

// =====================================================================
// Preview
// =====================================================================
