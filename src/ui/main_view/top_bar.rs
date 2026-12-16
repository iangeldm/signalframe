// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Barra superior.

use super::*;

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

/// Que un clic en un control de la barra superior no llegue a la propia barra:
/// su `on_double_click` maximiza la ventana, y dos clics seguidos en un botón
/// (p. ej. «Horizontal») no deben hacerlo.
pub(super) fn own_clicks<E: InteractiveElement>(el: E) -> E {
    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

impl Render for TopBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        TitleBar::new()
            .h(px(TOP_HEIGHT))
            .bg(theme.title_bar)
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .gap_2()
                    // En Windows no hay barra de menús global: el menú de la app va aquí.
                    .child(own_clicks(div().id("app-menu-area")).child(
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
                    ))
                    .child(div().text_color(theme.muted_foreground).text_xs().child("/"))
                    .child(div().text_sm().text_color(theme.muted_foreground).child(m.config.active_scene().name.clone())),
            )
            .child(
                h_flex()
                    .gap_2()
                    .pr_3()
                    .children(super::super::update::button(&m.updater, cx))
                    .when(stats.streaming, |el| {
                        el.child(badge(trf!("EN VIVO  {}", "LIVE  {}", format_clock(stats.stream_secs)), palette::live()))
                    })
                    .when(stats.recording, |el| {
                        el.child(badge(format!("REC  {}", format_clock(stats.record_secs)), palette::live()))
                    })
                    .map(|el| {
                        if !m.config.vertical.enabled {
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
                                        el.bg(theme.secondary_active)
                                            .text_color(theme.foreground)
                                            .shadow(vec![BoxShadow {
                                                color: hsla(0., 0., 0., 0.35),
                                                offset: point(px(0.), px(1.)),
                                                blur_radius: px(2.),
                                                spread_radius: px(0.),
                                                inset: false,
                                            }])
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
                        el.child(own_clicks(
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
                        ))
                    })
                    .when(m.has_chat_accounts(), |el| {
                        el.child(own_clicks(
                            super::super::live_panel::toggle_button(m.config.ui.twitch_panel)
                                .on_click(on(&main, |m, _: &ClickEvent, _, cx| m.toggle_chat_panel(cx))),
                        ))
                    })
                    .child(own_clicks(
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
                    ))
                    .child(own_clicks(
                        Button::new("open-settings")
                            .ghost()
                            .small()
                            .icon(IconName::Settings)
                            .tooltip(tr("Ajustes (Ctrl+,)", "Settings (Ctrl+,)"))
                            .on_click(on(&main, |m, _: &ClickEvent, window, cx| settings::open(m, window, cx))),
                    )),
            )
    }
}

// =====================================================================
// Preview
// =====================================================================
