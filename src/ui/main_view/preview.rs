// SPDX-License-Identifier: GPL-3.0-only
// Copyright © 2026 Miguel Ángel Durán (midudev). Additional terms under
// section 7 of the license (attribution, trademarks): see NOTICE.md.
//! Preview interactivo de los lienzos.

use super::*;

pub(super) struct PreviewView {
    pub(super) main: Entity<MainView>,
    pub(super) engine: Engine,
    pub(super) bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    #[cfg(test)]
    pub(super) renders: usize,
    pub(super) _subs: [Subscription; 2],
}

/// Alto reservado sobre cada lienzo para su nombre cuando se ven los dos.
pub(super) const CANVAS_LABEL: f32 = 22.;
/// Separación entre lienzos cuando se ven los dos.
pub(super) const CANVAS_GAP: f32 = 16.;

pub(super) type CanvasRects = ArrayVec<(Canvas, Bounds<Pixels>), 2>;

/// Dónde se pinta cada lienzo dentro del contenedor. Uno solo ocupa todo lo
/// que puede ("contain"); varios van uno al lado del otro, a la misma altura y
/// con su nombre encima, centrados como grupo.
pub(super) fn canvas_rects(container: Bounds<Pixels>, canvases: &[(Canvas, (u32, u32))]) -> CanvasRects {
    if let [(canvas, size)] = canvases {
        return [(*canvas, video_rect(container, *size))].into_iter().collect();
    }
    let (cw, ch): (f32, f32) = (container.size.width.into(), container.size.height.into());
    let aspects = canvases.iter().map(|(_, (w, h))| *w as f32 / (*h).max(1) as f32);
    let aspect_sum: f32 = aspects.clone().sum();
    let gap = CANVAS_GAP * canvases.len().saturating_sub(1) as f32;
    let h = (ch - CANVAS_LABEL).min((cw - gap) / aspect_sum.max(0.01)).max(1.);
    let total = h * aspect_sum + gap;
    let mut x = (cw - total) / 2.;
    let y = (ch - h - CANVAS_LABEL) / 2. + CANVAS_LABEL;
    canvases
        .iter()
        .zip(aspects)
        .map(|((canvas, _), aspect)| {
            let rect = Bounds {
                origin: point(container.origin.x + px(x), container.origin.y + px(y)),
                size: size(px(h * aspect), px(h)),
            };
            x += h * aspect + CANVAS_GAP;
            (*canvas, rect)
        })
        .collect()
}

/// Nombre del lienzo encima de él; el que se edita, resaltado y con un punto de acento.
pub(super) fn paint_canvas_label(
    canvas: Canvas,
    rect: Bounds<Pixels>,
    active: bool,
    foreground: Hsla,
    muted: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let mut font = window.text_style().font();
    if active {
        font.weight = FontWeight::SEMIBOLD;
    }
    let text: SharedString = canvas.label().into();
    let run = TextRun {
        len: text.len(),
        font,
        color: if active { foreground } else { muted },
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line_height = px(16.);
    let top = rect.origin.y - px(CANVAS_LABEL) + (px(CANVAS_LABEL - 4.) - line_height) / 2.;
    let mut x = rect.origin.x;
    if active {
        let dot = px(6.);
        let bounds = Bounds { origin: point(x, top + (line_height - dot) / 2.), size: size(dot, dot) };
        window.paint_quad(fill(bounds, palette::live()).corner_radii(dot / 2.));
        x += dot + px(6.);
    }
    let line = window.text_system().shape_line(text, px(12.), &[run], None);
    let _ = line.paint(point(x, top), line_height, TextAlign::Left, None, window, cx);
}

/// Rectángulo del vídeo dentro del contenedor (ajuste "contain").
pub(super) fn video_rect(container: Bounds<Pixels>, canvas: (u32, u32)) -> Bounds<Pixels> {
    let (cw, ch): (f32, f32) = (container.size.width.into(), container.size.height.into());
    let aspect = canvas.0.max(1) as f32 / canvas.1.max(1) as f32;
    let (w, h) = if cw / ch.max(1.) > aspect { (ch * aspect, ch) } else { (cw, cw / aspect) };
    Bounds {
        origin: point(container.origin.x + px((cw - w) / 2.), container.origin.y + px((ch - h) / 2.)),
        size: size(px(w), px(h)),
    }
}

impl PreviewView {
    pub(super) fn new(
        main: Entity<MainView>,
        engine: Engine,
        frames: async_channel::Receiver<()>,
        meters: Entity<Meters>,
        cx: &mut Context<Self>,
    ) -> Self {
        let signal = main.read(cx).preview_signal.clone();
        let _subs = [cx.observe(&main, |_, _, cx| cx.notify()), cx.observe(&signal, |_, _, cx| cx.notify())];
        // En los tests headless el planificador es determinista y no admite
        // despertares desde el hilo del compositor.
        #[cfg(not(test))]
        cx.spawn(async move |this, cx| {
            let mut n = 0u64;
            while frames.recv().await.is_ok() {
                n += 1;
                if n.is_multiple_of(30) && debug_ui() {
                    eprintln!("[ui] preview frame {n}");
                }
                // Los vúmetros se leen en el mismo repintado que el frame.
                if this.update(cx, |_, cx| {
                    cx.notify();
                    meters.update(cx, |m, cx| m.preview_frame(cx));
                }).is_err() {
                    break;
                }
            }
            if debug_ui() {
                eprintln!("[ui] preview loop ended after {n} frames");
            }
        })
        .detach();
        #[cfg(test)]
        drop((frames, meters));
        Self {
            main,
            engine,
            bounds: Rc::new(Cell::new(None)),
            #[cfg(test)]
            renders: 0,
            _subs,
        }
    }

    /// Rectángulos en pantalla de los lienzos visibles según el último frame pintado.
    pub(super) fn rects(&self, cx: &App) -> CanvasRects {
        let Some(container) = self.bounds.get() else { return CanvasRects::new() };
        canvas_rects(container, &self.main.read(cx).shown_canvas_sizes())
    }

    /// X para quitar el mensaje del chat, en su esquina. Es de la interfaz: no sale en el directo.
    pub(super) fn hide_chat_buttons(&self, cx: &App) -> Vec<AnyElement> {
        const SIZE: f32 = 24.;
        let m = self.main.read(cx);
        let Some(container) = self.bounds.get().filter(|_| m.chat_highlight.is_some()) else { return Vec::new() };
        let button = |(canvas, rect): (Canvas, Bounds<Pixels>)| {
            let (x, y, w, _) = self.engine.chat_rect(canvas)?;
            let k = f32::from(rect.size.width) / m.config.canvas_size(canvas).0.max(1) as f32;
            let corner = rect.origin - container.origin + point(px((x + w) * k), px(y * k));
            let chat = m.chat.clone();
            Some(
                div()
                    .id(("hide-chat", canvas as usize))
                    .debug_selector(|| "hide-chat".into())
                    .absolute()
                    .left(corner.x - px(SIZE / 2.))
                    .top(corner.y - px(SIZE / 2.))
                    .size(px(SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(gpui_kit::white())
                    .shadow_md()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0xDCDCDC)))
                    // Pulsarla no selecciona la fuente que hay debajo.
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| chat.update(cx, |c, cx| c.hide_on_stream(cx)))
                    .tooltip(|window, cx| Tooltip::new(tr("Quitar del directo", "Remove from stream")).build(window, cx))
                    .child(Icon::new(IconName::Close).with_size(px(14.)).text_color(palette::on_selected()))
                    .into_any_element(),
            )
        };
        self.rects(cx).into_iter().filter_map(button).collect()
    }

    /// Marca de las fuentes que sólo salen en Twitch: un marco discontinuo y una
    /// etiqueta. Es de la interfaz: no sale en el directo.
    pub(super) fn twitch_marks(&self, cx: &App) -> Vec<AnyElement> {
        let m = self.main.read(cx);
        let Some(container) = self.bounds.get() else { return Vec::new() };
        let purple = rgb(super::super::TWITCH_PURPLE);
        let mut marks = Vec::new();
        for (canvas, rect) in self.rects(cx) {
            let k = f32::from(rect.size.width) / m.config.canvas_size(canvas).0.max(1) as f32;
            for source in m.config.active_scene().sources.iter().filter(|s| s.kind.twitch_only()) {
                let layout = source.layout(canvas);
                if !layout.visible || layout.w < 1. || layout.h < 1. {
                    continue;
                }
                let origin = rect.origin - container.origin + point(px(layout.x * k), px(layout.y * k));
                let tag = h_flex()
                    .absolute()
                    .top_0()
                    .left_0()
                    .gap_1()
                    .px_1p5()
                    .py_0p5()
                    .rounded_br(px(4.))
                    .bg(purple)
                    .text_color(gpui_kit::white())
                    .text_xs()
                    .child(super::super::twitch_glyph().with_size(px(11.)))
                    .child(tr("Sólo Twitch", "Twitch only"));
                marks.push(
                    div()
                        .debug_selector(|| "twitch-only".into())
                        .absolute()
                        .left(origin.x)
                        .top(origin.y)
                        .w(px(layout.w * k))
                        .h(px(layout.h * k))
                        .border_1()
                        .border_dashed()
                        .border_color(purple)
                        .child(tag)
                        .into_any_element(),
                );
            }
        }
        marks
    }

    /// Lienzo bajo el puntero; fuera de todos, el que se edita (p. ej. al
    /// agarrar un tirador que sobresale del lienzo).
    pub(super) fn canvas_at(&self, position: Point<Pixels>, cx: &App) -> Canvas {
        self.rects(cx)
            .into_iter()
            .find(|(_, rect)| rect.contains(&position))
            .map_or_else(|| self.main.read(cx).editing_canvas(), |(canvas, _)| canvas)
    }

    /// Convierte una posición de ventana a coordenadas de un lienzo y devuelve
    /// también cuántos píxeles de lienzo equivalen a un píxel de pantalla.
    pub(super) fn to_canvas(&self, position: Point<Pixels>, canvas: Canvas, cx: &App) -> Option<((f32, f32), f32)> {
        let rect = self.rects(cx).into_iter().find(|(c, _)| *c == canvas)?.1;
        let (rw, rh): (f32, f32) = (rect.size.width.into(), rect.size.height.into());
        if rw < 1. || rh < 1. {
            return None;
        }
        let x: f32 = (position.x - rect.origin.x).into();
        let y: f32 = (position.y - rect.origin.y).into();
        let scale = self.main.read(cx).config.canvas_size(canvas).0 as f32 / rw;
        Some(((x * scale, y * scale), scale))
    }
}

impl Render for PreviewView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.renders += 1;
        }
        if debug_ui() {
            static RENDERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let n = RENDERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if n.is_multiple_of(30) {
                eprintln!("[ui] preview render {n}");
            }
        }
        let m = self.main.read(cx);
        let editing = m.editing_canvas();
        let canvas_size = m.config.canvas_size(editing);
        let canvases = m.shown_canvas_sizes();
        let selection = m.selected.and_then(|id| m.config.active_scene().sources.iter().find(|s| s.id == id)).map(|source| {
            let layout = source.layout(editing);
            ((layout.x, layout.y, layout.w, layout.h), layout.crop, source.locked)
        });
        let empty = m.config.active_scene().sources.is_empty();
        self.engine.preview_seen();
        let frames: ArrayVec<(Canvas, crate::engine::sys::PixelBuffer), 2> =
            canvases.iter().filter_map(|(c, _)| Some((*c, self.engine.preview_frame(*c)?))).collect();
        let hide_chat = self.hide_chat_buttons(cx);
        let twitch_marks = self.twitch_marks(cx);
        let muted = cx.theme().muted_foreground;
        let foreground = cx.theme().foreground;

        let engine = self.engine.clone();
        let bounds_cell = self.bounds.clone();
        let accent = palette::live();
        div()
            .id("stage")
            .flex_1()
            .min_h(px(PREVIEW_MIN_HEIGHT))
            .w_full()
            .bg(palette::stage())
            .p(px(STAGE_PADDING))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    // Con los dos lienzos a la vista, se edita el que se pulsa.
                    let canvas = this.canvas_at(ev.position, cx);
                    this.main.update(cx, |m, cx| m.set_editing(canvas, cx));
                    if let Some((pos, scale)) = this.to_canvas(ev.position, canvas, cx) {
                        let alt = ev.modifiers.alt;
                        this.main.update(cx, |m, cx| m.preview_mouse_down(pos, HANDLE * scale, alt, cx));
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let canvas = this.main.read(cx).editing_canvas();
                if let Some((pos, scale)) = this.to_canvas(ev.position, canvas, cx) {
                    let free = ev.modifiers.shift;
                    this.main.update(cx, |m, cx| m.preview_mouse_move(pos, free, 8. * scale, cx));
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.main.update(cx, |m, cx| m.preview_mouse_up(cx))),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.main.update(cx, |m, cx| m.preview_mouse_up(cx))),
            )
            .child(
                div()
                    .relative()
                    .size_full()
                    .child({
                        let canvases = canvases.clone();
                        canvas(
                            move |bounds, window, _| {
                                bounds_cell.set(Some(bounds));
                                let rects = canvas_rects(bounds, &canvases);
                                let scale = window.scale_factor();
                                for ((canvas, rect), (_, size)) in rects.iter().zip(&canvases) {
                                    let pw = (f32::from(rect.size.width) * scale) as u32;
                                    let ph = (f32::from(rect.size.height) * scale) as u32;
                                    engine.set_preview_size(*canvas, pw.min(size.0), ph.min(size.1));
                                }
                                rects
                            },
                            move |_, rects, window, cx| {
                                for (canvas, rect) in &rects {
                                    if let Some((_, frame)) = frames.iter().find(|(c, _)| c == canvas) {
                                        super::super::preview_image::paint(window, *rect, *canvas, frame);
                                    }
                                }
                                if rects.len() > 1 {
                                    for (canvas, rect) in &rects {
                                        paint_canvas_label(*canvas, *rect, *canvas == editing, foreground, muted, window, cx);
                                    }
                                }
                            },
                        )
                        .absolute()
                        .size_full()
                    })
                    .when(empty, |el| {
                        el.child(
                            v_flex()
                                .absolute()
                                .size_full()
                                .items_center()
                                .justify_center()
                                .gap_1()
                                .text_color(muted)
                                .child(AppIcon::Layers.icon().with_size(px(28.)))
                                .child(div().text_sm().child(tr("Escena vacía", "Empty scene")))
                                .child(div().text_xs().child(tr(
                                    "Añade una fuente con «+» en el panel Fuentes",
                                    "Add a source with “+” in the Sources panel",
                                ))),
                        )
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let Some(((x, y, w, h), crop, locked)) = selection else { return };
                                let Some((_, rect)) =
                                    canvas_rects(bounds, &canvases).into_iter().find(|(c, _)| *c == editing)
                                else {
                                    return;
                                };
                                let k = f32::from(rect.size.width) / canvas_size.0.max(1) as f32;
                                let color = if locked { palette::warn() } else { accent };
                                let left = rect.origin.x + px(x * k);
                                let top = rect.origin.y + px(y * k);
                                let (bw, bh) = (px(w * k), px(h * k));
                                let t = px(1.5);
                                let quad = |x: Pixels, y: Pixels, w: Pixels, h: Pixels| Bounds {
                                    origin: point(x, y),
                                    size: size(w, h),
                                };
                                // Los lados recortados se marcan en verde.
                                for (edge, cropped) in [
                                    (quad(left, top, bw, t), crop.top > 0.),
                                    (quad(left, top + bh - t, bw, t), crop.bottom > 0.),
                                    (quad(left, top, t, bh), crop.left > 0.),
                                    (quad(left + bw - t, top, t, bh), crop.right > 0.),
                                ] {
                                    window.paint_quad(fill(edge, if cropped { palette::ok() } else { color }));
                                }
                                if !locked {
                                    let hs = px(HANDLE);
                                    for ((hx, hy), edges) in handles((x * k, y * k, w * k, h * k)) {
                                        // Esquinas cuadradas; laterales alargados en el sentido del borde.
                                        let (hw, hh) = match edges {
                                            TOP | BOTTOM => (hs * 1.6, hs * 0.7),
                                            LEFT | RIGHT => (hs * 0.7, hs * 1.6),
                                            _ => (hs, hs),
                                        };
                                        let (hx, hy) = (rect.origin.x + px(hx), rect.origin.y + px(hy));
                                        let handle = quad(hx - hw / 2., hy - hh / 2., hw, hh);
                                        window.paint_quad(fill(handle, gpui_kit::white()));
                                        let inner = quad(hx - hw / 2. + t, hy - hh / 2. + t, hw - t * 2., hh - t * 2.);
                                        window.paint_quad(fill(inner, color));
                                    }
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
                    .children(twitch_marks)
                    .children(hide_chat),
            )
    }
}

// =====================================================================
// Paneles inferiores
// =====================================================================
