//! El chat en su propia ventana, para llevarlo a otro monitor. Es el mismo chat
//! que el del panel, con su filtro, su desplazamiento y su tamaño de letra.

use super::live_panel::LivePanel;
use super::main_view::{MainView, TOP_HEIGHT, caption_buttons};
use super::{ChatZoomIn, ChatZoomOut, ChatZoomReset, CloseChatWindow, lucide, palette, window_options};
use crate::i18n::tr;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

const SIZE: Size<Pixels> = size(px(400.), px(680.));
const MIN_SIZE: Size<Pixels> = size(px(300.), px(320.));

pub struct ChatWindow {
    main: Entity<MainView>,
    panel: Entity<LivePanel>,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

/// Abre la ventana del chat o, si ya está abierta, la trae delante.
pub fn open(main: &Entity<MainView>, cx: &mut App) {
    if let Some(handle) = main.read(cx).chat_window {
        handle.update(cx, |_, window, _| window.activate_window()).ok();
        return;
    }
    let saved = main.read(cx).config.ui.chat_window.bounds;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(starting_bounds(saved, cx))),
        window_min_size: Some(MIN_SIZE),
        ..window_options("Chat · SignalFrame")
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| ChatWindow::new(main.clone(), window, cx)));
    match opened {
        Ok((handle, _)) => main.update(cx, |m, cx| {
            m.chat_window = Some(handle);
            m.config.ui.chat_window.open = true;
            m.settings_changed(cx);
        }),
        Err(e) => log::error!("No se pudo abrir la ventana del chat: {e:#}"),
    }
}

/// Donde se dejó, si ese monitor sigue ahí; si no, centrada.
fn starting_bounds(saved: Option<[f32; 4]>, cx: &App) -> Bounds<Pixels> {
    saved
        .filter(|saved| saved.iter().all(|v| v.is_finite()))
        .map(|[x, y, w, h]| Bounds {
            origin: point(px(x), px(y)),
            size: size(px(w).max(MIN_SIZE.width), px(h).max(MIN_SIZE.height)),
        })
        .filter(|bounds| {
            // Basta con poder agarrar la barra de título.
            let title = bounds.origin + point(bounds.size.width / 2., px(TOP_HEIGHT / 2.));
            cx.displays().iter().any(|display| display.bounds().contains(&title))
        })
        .unwrap_or_else(|| Bounds::centered(None, SIZE, cx))
}

/// Mantiene la ventana por encima de las demás, o deja de hacerlo.
fn set_on_top(window: &Window, on_top: bool) {
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(handle) = handle.as_raw()
    {
        ::platform::shell::set_window_on_top(handle.hwnd.get(), on_top);
    }
}

impl ChatWindow {
    fn new(main: Entity<MainView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let panel = cx.new(|cx| LivePanel::detached(main.clone(), window, cx));
        if main.read(cx).config.ui.chat_window.on_top {
            set_on_top(window, true);
        }
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let _subs = vec![
            // La barra de título enseña el estado de cada plataforma.
            cx.observe(&panel, |_, _, cx| cx.notify()),
            cx.observe_window_bounds(window, |this: &mut Self, window, cx| {
                // Maximizada no cambia el sitio al que volver.
                let WindowBounds::Windowed(Bounds { origin, size }) = window.window_bounds() else { return };
                let bounds = [origin.x, origin.y, size.width, size.height].map(f32::from);
                this.main.update(cx, |m, _| m.remember_chat_window(bounds));
            }),
            cx.on_release(|this: &mut Self, cx| {
                this.main.update(cx, |m, cx| {
                    m.chat_window = None;
                    cx.notify();
                });
            }),
        ];
        // Mientras se usa el chat, el preview sigue fluido como con la ventana principal delante.
        cx.observe_window_activation(window, |this: &mut Self, window, cx| {
            this.main.read(cx).engine.set_preview_background(!window.is_window_active());
        })
        .detach();
        // Cerrarla devuelve el chat al panel. Al salir de la app se cierra sin
        // pasar por aquí, así que la próxima vez vuelve a abrirse.
        let owner = main.downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            owner.update(cx, |m, cx| {
                m.config.ui.chat_window.open = false;
                m.config.ui.twitch_panel = true;
                m.settings_changed(cx);
            })
            .ok();
            true
        });
        Self { main, panel, focus, _subs }
    }

    fn zoom(&mut self, steps: Option<i32>, cx: &mut Context<Self>) {
        self.main.update(cx, |m, cx| m.zoom_chat_window(steps, cx));
        self.panel.update(cx, |panel, cx| panel.scale_changed(cx));
    }

    fn title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let on_top = self.main.read(cx).config.ui.chat_window.on_top;
        let weak = cx.entity().downgrade();
        h_flex()
            .flex_none()
            .w_full()
            .h(px(TOP_HEIGHT))
            .pl_3()
            .gap_2()
            .bg(theme.title_bar)
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .id("chat-window-drag")
                    .flex_1()
                    .min_w(px(40.))
                    .h_full()
                    .gap_3()
                    .overflow_hidden()
                    .window_control_area(WindowControlArea::Drag)
                    .child(div().text_sm().font_semibold().child("Chat"))
                    .children(self.panel.read(cx).platform_dots(cx)),
            )
            .child(
                Button::new("chat-window-zoom")
                    .ghost()
                    .small()
                    .icon(lucide("a-large-small"))
                    .tooltip(tr("Tamaño de letra", "Text size"))
                    .dropdown_menu(move |menu, _, _| {
                        let item = |label: &'static str, steps: Option<i32>| {
                            let weak = weak.clone();
                            PopupMenuItem::new(label).on_click(move |_, _, cx| {
                                weak.update(cx, |this, cx| this.zoom(steps, cx)).ok();
                            })
                        };
                        menu.item(item(tr("Agrandar (Ctrl +)", "Larger (Ctrl +)"), Some(1)))
                            .item(item(tr("Reducir (Ctrl -)", "Smaller (Ctrl -)"), Some(-1)))
                            .item(item(tr("Tamaño normal (Ctrl 0)", "Normal size (Ctrl 0)"), None))
                    }),
            )
            .child(
                Button::new("chat-window-pin")
                    .debug_selector(|| "chat-window-pin".into())
                    .ghost()
                    .small()
                    .icon(lucide("pin"))
                    .selected(on_top)
                    .tooltip(if on_top {
                        tr("Dejar de tenerla siempre encima", "Stop keeping it on top")
                    } else {
                        tr("Tenerla siempre encima", "Keep it on top")
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        set_on_top(window, !on_top);
                        this.main.update(cx, |m, cx| {
                            m.config.ui.chat_window.on_top = !on_top;
                            m.settings_changed(cx);
                        });
                        cx.notify();
                    })),
            )
            .child(caption_buttons(window.is_maximized(), theme.foreground))
    }
}

impl Render for ChatWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .key_context("ChatWindow")
            .track_focus(&self.focus)
            .bg(palette::panel())
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &ChatZoomIn, _, cx| this.zoom(Some(1), cx)))
            .on_action(cx.listener(|this, _: &ChatZoomOut, _, cx| this.zoom(Some(-1), cx)))
            .on_action(cx.listener(|this, _: &ChatZoomReset, _, cx| this.zoom(None, cx)))
            .on_action(cx.listener(|this, _: &CloseChatWindow, window, cx| {
                this.main.update(cx, |m, cx| {
                    m.config.ui.chat_window.open = false;
                    m.config.ui.twitch_panel = true;
                    m.settings_changed(cx);
                });
                window.remove_window();
            }))
            .child(self.title_bar(window, cx))
            .child(self.panel.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_support::{frame, open_shell, test_config};
    // `gpui_kit::*` también exporta un `test`.
    use core::prelude::v1::test;

    #[gpui_kit::test]
    #[cfg_attr(not(debug_assertions), ignore = "los selectores de depuración sólo existen en debug")]
    fn the_chat_moves_to_its_window_and_back(cx: &mut TestAppContext) {
        let mut config = test_config("chat-window");
        config.ui.twitch_panel = true;
        config.kick_chat_channel = "canal".into();
        let (handle, shell) = open_shell(cx, config, None);
        cx.update(crate::ui::bind_keys);
        cx.update_window(handle, |_, window, cx| frame(window, cx)).unwrap();
        let main = shell.read_with(cx, |s, _| s.main().clone());
        let mut window = VisualTestContext::from_window(handle, cx);
        let button = window.debug_bounds("chat-panel-detach").expect("botón de sacar el chat");
        window.simulate_click(button.center(), Modifiers::default());
        window.run_until_parked();
        assert!(shell.read_with(cx, |s, _| s.chat_panel().is_none()), "el panel deja su sitio al preview");
        let chat = main.read_with(cx, |m, _| m.chat_window).expect("ventana del chat");
        assert_eq!(cx.windows().len(), 2);
        cx.update(|cx| open(&main, cx));
        assert_eq!(cx.windows().len(), 2, "sólo hay una");

        // Su tamaño de letra es suyo.
        cx.update_window(chat, |_, window, cx| frame(window, cx)).unwrap();
        let mut window = VisualTestContext::from_window(chat, cx);
        assert!(window.debug_bounds("chat-messages").is_some());
        let zoom = |cx: &VisualTestContext| main.read_with(cx, |m, _| (m.config.ui.chat_window.zoom, m.config.ui.chat_zoom));
        window.simulate_keystrokes("ctrl-+ ctrl-= ctrl-+ ctrl--");
        assert_eq!(zoom(&window), (2, 0));
        window.simulate_keystrokes("ctrl-0");
        assert_eq!(zoom(&window), (0, 0));

        // Alt+F4 cierra sólo esta ventana y el chat vuelve al panel.
        window.simulate_keystrokes("alt-f4");
        window.run_until_parked();
        assert_eq!(cx.windows().len(), 1);
        assert!(main.read_with(cx, |m, _| m.chat_window.is_none() && !m.config.ui.chat_window.open));
        assert!(shell.read_with(cx, |s, _| s.chat_panel().is_some()));
        main.update(cx, |m, _| m.engine.shutdown());
    }

    #[gpui_kit::test]
    fn a_window_left_open_comes_back_on_a_visible_monitor(cx: &mut TestAppContext) {
        let mut config = test_config("chat-window-saved");
        config.kick_chat_channel = "canal".into();
        config.ui.chat_window = crate::config::ChatWindowSettings { open: true, ..Default::default() };
        let (_, shell) = open_shell(cx, config, None);
        cx.run_until_parked();
        let main = shell.read_with(cx, |s, _| s.main().clone());
        assert!(main.read_with(cx, |m, _| m.chat_window.is_some()));
        cx.update(|cx| {
            let screen = cx.displays()[0].bounds();
            let inside = [f32::from(screen.origin.x) + 20., f32::from(screen.origin.y) + 20., 500., 600.];
            assert_eq!(starting_bounds(Some(inside), cx).size, size(px(500.), px(600.)));
            let centered = starting_bounds(None, cx);
            assert_eq!(starting_bounds(Some([-9000., -9000., 500., 600.]), cx), centered, "su monitor ya no está");
            assert_eq!(starting_bounds(Some([f32::NAN, 0., 1., 1.]), cx), centered);
        });
        main.update(cx, |m, _| m.engine.shutdown());
    }
}
