//! Diálogos del mezclador: los filtros de una entrada y añadir entradas nuevas
//! (el sonido de una aplicación u otro micrófono).

use super::main_view::{MainView, meter_scale};
use super::meters::{self, FLOOR_DB, Meters};
use super::{AppIcon, lucide, palette};
use crate::config::{AudioFilter, AudioInputId, ExtraAudioKind, FilterPreset, FilterSlot};
use crate::engine::devices;
use crate::i18n::tr;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::time::Duration;

/// Nombre de una entrada del mezclador.
fn input_name(m: &MainView, input: AudioInputId) -> String {
    match input {
        AudioInputId::Mic => tr("Micrófono", "Microphone").into(),
        AudioInputId::System => tr("Audio del sistema", "System audio").into(),
        AudioInputId::Extra(id) => {
            m.config.audio.extras.iter().find(|e| e.id == id).map(|e| e.name.clone()).unwrap_or_default()
        }
    }
}

const DIALOG_WIDTH: f32 = 800.;
const EDITOR_HEIGHT: f32 = 460.;
const LIST_WIDTH: f32 = 264.;
/// Cada cuánto se lee el nivel de una entrada adicional.
const LEVEL_INTERVAL: Duration = Duration::from_millis(33);

pub fn open(m: &mut MainView, input: AudioInputId, window: &mut Window, cx: &mut Context<MainView>) {
    let title = trf!("Filtros · {}", "Filters · {}", input_name(m, input));
    let filters = m.config.audio.filters(input).to_vec();
    let main = cx.entity().downgrade();
    let meters = m.meters.clone();
    let level = meters.map(|meters| cx.new(|cx| InputLevel::new(main.clone(), meters, input, cx)));
    let editor = cx.new(|cx| {
        let mut editor =
            FilterEditor { main, input, filters, selected: 0, undo: None, listening: false, sliders: Vec::new(), _subs: Vec::new() };
        editor.rebuild(cx);
        // Al cerrar el diálogo se deja de oír.
        cx.on_release(|this: &mut FilterEditor, cx| {
            if this.listening {
                this.main.update(cx, |m, _| m.engine.listen(None)).ok();
            }
        })
        .detach();
        editor
    });
    window.open_dialog(cx, move |dialog, window, _| {
        // Alto fijo: al cambiar de filtro el diálogo no salta. Cacheado, porque la
        // capa del diálogo se reconstruye con cada fotograma del preview.
        let height = (window.viewport_size().height - px(220.)).min(px(EDITOR_HEIGHT)).max(px(280.));
        dialog.title(title.clone()).w(px(DIALOG_WIDTH)).child(
            v_flex()
                .gap_3()
                .child(AnyView::from(editor.clone()).cached(StyleRefinement::default().w_full().h(height)))
                .children(level.clone()),
        )
    });
}

/// Nivel de la entrada tal como sale de sus filtros.
struct InputLevel {
    main: WeakEntity<MainView>,
    meters: Entity<Meters>,
    input: AudioInputId,
    /// Nivel mostrado y pico retenido (dB) de una entrada adicional: el micro y el
    /// sistema ya los lleva `Meters`.
    extra: [(f32, f32); 2],
    extra_live: bool,
    _updates: LevelUpdates,
}

/// Lo que mantiene al día el nivel mientras el diálogo está abierto.
enum LevelUpdates {
    Meters(#[allow(dead_code)] Subscription),
    Extra(#[allow(dead_code)] Task<()>),
}

impl InputLevel {
    fn new(main: WeakEntity<MainView>, meters: Entity<Meters>, input: AudioInputId, cx: &mut Context<Self>) -> Self {
        let updates = match input {
            AudioInputId::Extra(id) => LevelUpdates::Extra(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(LEVEL_INTERVAL).await;
                    if this.update(cx, |this: &mut Self, cx| this.read_extra(id, cx)).is_err() {
                        break;
                    }
                }
            })),
            _ => LevelUpdates::Meters(cx.observe(&meters, |_, _, cx| cx.notify())),
        };
        Self { main, meters, input, extra: [(FLOOR_DB, FLOOR_DB); 2], extra_live: false, _updates: updates }
    }

    fn read_extra(&mut self, id: u64, cx: &mut Context<Self>) {
        let Ok(levels) = self.main.read_with(cx, |m, _| m.engine.extra_levels()) else { return };
        let (peaks, live) = levels.into_iter().find(|(extra, ..)| *extra == id).map_or(((0., 0.), false), |(_, peaks, live)| (peaks, live));
        let before = (self.extra, self.extra_live);
        let dt = LEVEL_INTERVAL.as_secs_f32();
        for ((shown, held), peak) in self.extra.iter_mut().zip([peaks.0, peaks.1]) {
            *held = meters::hold(*held, meters::to_db(peak), dt);
            *shown = meters::follow(*shown, *held, dt);
        }
        self.extra_live = live;
        if before != (self.extra, live) {
            cx.notify();
        }
    }
}

impl Render for InputLevel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let levels = self.meters.read(cx);
        let audio = self.main.upgrade().map(|m| m.read(cx).config.audio.clone()).unwrap_or_default();
        let (db, live, enabled, muted) = match self.input {
            AudioInputId::Mic => ([levels.db[0], levels.db[1]], levels.mic_live, audio.mic_enabled, audio.mic_muted),
            AudioInputId::System => ([levels.db[2], levels.db[3]], levels.system_live, audio.system_enabled, audio.system_muted),
            AudioInputId::Extra(id) => {
                let muted = audio.extras.iter().any(|e| e.id == id && e.muted);
                (self.extra.map(|(shown, _)| shown), self.extra_live, true, muted)
            }
        };
        let peak = db[0].max(db[1]);
        let state = if !enabled {
            tr("Entrada desactivada", "Input disabled").to_string()
        } else if muted {
            tr("Silenciada", "Muted").into()
        } else if !live {
            tr("Sin señal", "No signal").into()
        } else if peak <= FLOOR_DB {
            tr("Silencio", "Silence").into()
        } else {
            format!("{peak:.0} dB")
        };
        let bar = |db: f32| {
            div().relative().h(px(6.)).w_full().rounded_full().bg(theme.muted).overflow_hidden().when(enabled && !muted, |el| {
                el.child(meter_scale(0., 0.2)).child(div().absolute().top_0().left_0().size_full().child(meter_scale(db, 1.)))
            })
        };
        h_flex()
            .gap_4()
            .child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(tr("Nivel de salida", "Output level")))
            .child(v_flex().flex_1().gap(px(3.)).children(db.map(bar)))
            .child(div().flex_none().w(px(120.)).text_right().text_xs().child(state))
    }
}

struct FilterEditor {
    main: WeakEntity<MainView>,
    input: AudioInputId,
    /// Copia de los filtros de la entrada: sólo se editan desde aquí.
    filters: Vec<FilterSlot>,
    /// Filtro cuyos ajustes se ven.
    selected: usize,
    /// Los filtros que había antes de poner un preajuste.
    undo: Option<Vec<FilterSlot>>,
    /// Se oye la entrada por los auriculares.
    listening: bool,
    /// Un deslizador por ajuste de cada filtro.
    sliders: Vec<Vec<Entity<SliderState>>>,
    _subs: Vec<Subscription>,
}

impl FilterEditor {
    /// Rehace los deslizadores tras añadir, quitar o mover filtros.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        self._subs.clear();
        self.sliders.clear();
        self.selected = self.selected.min(self.filters.len().saturating_sub(1));
        for (ix, slot) in self.filters.clone().into_iter().enumerate() {
            let mut row = Vec::new();
            for (n, (param, value)) in slot.filter.params().into_iter().enumerate() {
                let slider = cx.new(|_| SliderState::new().min(param.min).max(param.max).step(param.step).default_value(value));
                self._subs.push(cx.subscribe(&slider, move |this: &mut Self, _, event: &SliderEvent, cx| {
                    let (SliderEvent::Change(v) | SliderEvent::Release(v)) = event;
                    let value = v.start();
                    if let Some(slot) = this.filters.get_mut(ix)
                        && let Some((_, target)) = slot.filter.params_mut().into_iter().nth(n)
                    {
                        *target = value;
                        this.apply(cx);
                    }
                }));
                row.push(slider);
            }
            self.sliders.push(row);
        }
        cx.notify();
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        let (input, filters) = (self.input, self.filters.clone());
        self.undo = None;
        self.main
            .update(cx, |m, cx| {
                if let Some(target) = m.config.audio.filters_mut(input) {
                    *target = filters;
                    m.audio_changed(cx);
                }
            })
            .ok();
        cx.notify();
    }

    /// Se puede escuchar: los micrófonos. Lo que suena en el equipo ya se oye.
    fn can_listen(&self, cx: &App) -> bool {
        let Some(main) = self.main.upgrade() else { return false };
        let audio = &main.read(cx).config.audio;
        match self.input {
            AudioInputId::Mic => true,
            AudioInputId::System => false,
            AudioInputId::Extra(id) => {
                audio.extras.iter().any(|e| e.id == id && matches!(e.kind, ExtraAudioKind::Device { .. }))
            }
        }
    }

    fn toggle_listen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = !self.listening;
        let input = wanted.then_some(self.input);
        self.listening = self.main.update(cx, |m, _| m.engine.listen(input)).unwrap_or(false);
        if wanted && !self.listening {
            window.push_notification(
                Notification::warning(tr(
                    "Activa la entrada en el mezclador para poder escucharla.",
                    "Enable the input in the mixer to listen to it.",
                )),
                cx,
            );
        }
        cx.notify();
    }

    /// Cambia la lista de filtros (no sus valores).
    fn edit(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Vec<FilterSlot>)) {
        f(&mut self.filters);
        self.apply(cx);
        self.rebuild(cx);
    }

    fn add(&mut self, filter: AudioFilter, cx: &mut Context<Self>) {
        self.selected = self.filters.len();
        self.edit(cx, |f| f.push(filter.into()));
    }

    /// Mueve el filtro elegido un puesto y lo sigue.
    fn shift(&mut self, to: usize, cx: &mut Context<Self>) {
        let from = self.selected;
        if from < self.filters.len() && to < self.filters.len() {
            self.selected = to;
            self.edit(cx, |f| f.swap(from, to));
        }
    }

    fn use_preset(&mut self, preset: FilterPreset, cx: &mut Context<Self>) {
        let filters = preset.filters();
        if self.filters == filters {
            return;
        }
        let before = std::mem::replace(&mut self.filters, filters);
        self.selected = 0;
        self.apply(cx);
        self.undo = (!before.is_empty()).then_some(before);
        self.rebuild(cx);
    }

    fn undo_preset(&mut self, cx: &mut Context<Self>) {
        if let Some(before) = self.undo.take() {
            self.edit(cx, |f| *f = before);
        }
    }

    /// Preajustes a la vista, con el que está puesto en blanco, y el botón de escuchar.
    fn toolbar(&self, cx: &Context<Self>) -> Div {
        // Sin filtros, los preajustes de voz ya se ofrecen con su explicación al lado.
        let offered = self.filters.is_empty() && self.can_listen(cx);
        let presets = FilterPreset::ALL.into_iter().enumerate().filter(|_| !offered).map(|(ix, preset)| {
            let current = self.filters == preset.filters();
            Button::new(("filter-preset", ix))
                .debug_selector(move || format!("filter-preset-{ix}"))
                .small()
                .map(|b| if current { b.secondary().font_semibold() } else { b.outline() })
                .label(preset.label())
                .tooltip(preset.hint())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.use_preset(preset, cx)))
        });
        h_flex()
            .flex_none()
            .gap_2()
            .pt_2()
            .when(!offered, |el| el.child(div().text_xs().text_color(cx.theme().muted_foreground).child(tr("Preajustes", "Presets"))))
            .children(presets)
            .when(self.undo.is_some(), |el| {
                el.child(
                    Button::new("filter-undo")
                        .debug_selector(|| "filter-undo".into())
                        .ghost()
                        .small()
                        .icon(AppIcon::RotateCcw.icon())
                        .label(tr("Deshacer", "Undo"))
                        .tooltip(tr("Volver a los filtros que tenías", "Go back to the filters you had"))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo_preset(cx))),
                )
            })
            .child(div().flex_1())
            .when(self.can_listen(cx), |el| {
                el.child(
                    Button::new("filter-listen")
                        .debug_selector(|| "filter-listen".into())
                        .small()
                        .font_semibold()
                        .icon(lucide("headphones"))
                        .map(|b| if self.listening { b.danger() } else { b.secondary() })
                        .label(if self.listening { tr("Dejar de escuchar", "Stop listening") } else { tr("Escucharme", "Listen") })
                        .tooltip(tr(
                            "Oye tu voz con los filtros puestos. Sólo la oyes tú.",
                            "Hear your voice with the filters on. Only you hear it.",
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_listen(window, cx))),
                )
            })
    }

    /// Un filtro de la lista: interruptor y nombre.
    fn filter_row(&self, ix: usize, slot: &FilterSlot, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let on = ix == self.selected;
        h_flex()
            .id(("filter-row", ix))
            .debug_selector(move || format!("filter-row-{ix}"))
            .flex_none()
            .h(px(34.))
            .px_2p5()
            .gap_2p5()
            .rounded(theme.radius)
            .text_sm()
            .cursor_pointer()
            .map(|el| {
                if on {
                    el.bg(palette::row_selected()).text_color(palette::on_selected()).font_semibold()
                } else {
                    el.hover(|s| s.bg(palette::row_hover()))
                }
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.selected = ix;
                cx.notify();
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(14.))
                    .text_xs()
                    .text_color(if on { palette::on_selected_muted() } else { theme.muted_foreground })
                    .child((ix + 1).to_string()),
            )
            .child(div().flex_1().min_w_0().truncate().when(!slot.enabled, |el| el.opacity(0.55)).child(slot.filter.label()))
            .when(!slot.enabled, |el| {
                let muted = if on { palette::on_selected_muted() } else { theme.muted_foreground };
                el.child(div().flex_none().text_xs().text_color(muted).child(tr("apagado", "off")))
            })
    }

    /// Ajustes del filtro elegido, cada uno con lo que cambia al moverlo.
    fn details(&self, slot: &FilterSlot, cx: &Context<Self>) -> Div {
        let ix = self.selected;
        let last = self.filters.len() - 1;
        let muted = cx.theme().muted_foreground;
        let filter = slot.filter;
        let tool = |id: &'static str, icon: Icon, tip: &'static str| Button::new(id).ghost().small().icon(icon).tooltip(tip);
        let header = h_flex()
            .gap_1()
            .child(div().flex_1().min_w_0().text_lg().font_semibold().truncate().child(filter.label()))
            .child(
                tool("filter-up", IconName::ArrowUp.into(), tr("Aplicar antes", "Apply earlier"))
                    .disabled(ix == 0)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.shift(ix.saturating_sub(1), cx))),
            )
            .child(
                tool("filter-down", IconName::ArrowDown.into(), tr("Aplicar después", "Apply later"))
                    .disabled(ix == last)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.shift(ix + 1, cx))),
            )
            .child(
                tool("filter-reset", AppIcon::RotateCcw.icon(), tr("Valores de serie", "Default values"))
                    .disabled(filter == filter.reset())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.edit(cx, |f| {
                            if let Some(slot) = f.get_mut(ix) {
                                slot.filter = slot.filter.reset();
                            }
                        })
                    })),
            )
            .child(tool("filter-del", IconName::Delete.into(), tr("Quitar el filtro", "Remove the filter")).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.edit(cx, |f| {
                        if ix < f.len() {
                            f.remove(ix);
                        }
                    })
                },
            )))
            .child(div().w_2())
            .child(Switch::new(("filter-on", ix)).checked(slot.enabled).on_change(cx.listener(move |this, on: &bool, _, cx| {
                if let Some(slot) = this.filters.get_mut(ix) {
                    slot.enabled = *on;
                }
                this.apply(cx);
            })));
        let params = filter.params().into_iter().zip(self.sliders.get(ix).into_iter().flatten()).map(|((param, value), slider)| {
            let text = if param.step < 1. { format!("{value:.1} {}", param.unit) } else { format!("{value:.0} {}", param.unit) };
            v_flex()
                .gap_1p5()
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().flex_none().text_sm().child(param.label))
                        .child(div().flex_1().min_w_0().truncate().text_xs().text_color(muted).child(param.hint))
                        .child(div().flex_none().text_sm().font_medium().child(text)),
                )
                .child(Slider::new(slider).disabled(!slot.enabled))
        });
        v_flex()
            .gap_5()
            .child(v_flex().gap_1().child(header).child(div().text_sm().text_color(muted).child(filter.hint())))
            .children(params)
    }

    /// Sin filtros: con qué empezar.
    fn empty_state(&self, cx: &Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let text = match self.input {
            AudioInputId::Mic => tr(
                "Ahora se usa el procesado de voz de Ajustes → Audio. Empieza con un preajuste y retócalo, o añade los filtros de uno en uno.",
                "Right now it uses the voice processing in Settings → Audio. Start with a preset and tweak it, or add filters one by one.",
            ),
            _ => tr(
                "El sonido pasa tal cual. Añade los filtros que quieras a la izquierda.",
                "The sound goes through as is. Add the filters you want on the left.",
            ),
        };
        let presets = FilterPreset::ALL.into_iter().enumerate().map(|(ix, preset)| {
            h_flex()
                .id(("filter-start", ix))
                .debug_selector(move || format!("filter-start-{ix}"))
                .gap_3()
                .px_3()
                .py_2p5()
                .rounded(cx.theme().radius)
                .cursor_pointer()
                .hover(|s| s.bg(palette::row_hover()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.use_preset(preset, cx)))
                .child(
                    v_flex()
                        .flex_1()
                        .gap_0p5()
                        .child(div().text_sm().font_medium().child(preset.label()))
                        .child(div().text_xs().text_color(muted).child(preset.hint())),
                )
                .child(lucide("chevron-right").small().text_color(muted))
        });
        v_flex()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_lg().font_semibold().child(tr("Sin filtros", "No filters")))
                    .child(div().text_sm().text_color(muted).child(text)),
            )
            // Los preajustes son de voz: para el sonido del equipo no sirven.
            .when(self.can_listen(cx), |el| el.child(v_flex().gap_0p5().children(presets)))
    }
}

impl Render for FilterEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        let add = Button::new("filter-add")
            .debug_selector(|| "filter-add".into())
            .outline()
            .small()
            .w_full()
            .icon(IconName::Plus)
            .label(tr("Añadir filtro", "Add filter"))
            .dropdown_menu(move |mut menu, _, _| {
                for filter in AudioFilter::DEFAULTS {
                    let weak = weak.clone();
                    menu = menu.item(PopupMenuItem::new(filter.label()).on_click(move |_, _, cx| {
                        weak.update(cx, |this, cx| this.add(filter, cx)).ok();
                    }));
                }
                menu
            });
        let theme = cx.theme();
        let list = v_flex()
            .flex_none()
            .w(px(LIST_WIDTH))
            .h_full()
            .gap_2()
            .child(
                div().flex_1().min_h_0().child(
                    v_flex()
                        .size_full()
                        .gap(px(2.))
                        .children(self.filters.iter().enumerate().map(|(ix, slot)| self.filter_row(ix, slot, cx)))
                        .overflow_y_scrollbar(),
                ),
            )
            .child(add)
            .child(div().text_xs().text_color(theme.muted_foreground).child(tr(
                "Se aplican en este orden. Uno apagado no gasta CPU.",
                "Applied in this order. One that's off uses no CPU.",
            )));
        let details = match self.filters.get(self.selected) {
            Some(slot) => self.details(slot, cx),
            None => self.empty_state(cx),
        };
        v_flex()
            .size_full()
            .gap_3()
            .child(self.toolbar(cx))
            .when(self.listening, |el| {
                el.child(div().flex_none().text_xs().text_color(palette::warn()).child(tr(
                    "Usa auriculares: con altavoces, el micro se oiría a sí mismo. Sólo lo oyes tú, con un ligero retraso.",
                    "Use headphones: with speakers, the mic would pick itself up. Only you hear it, slightly delayed.",
                )))
            })
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap_4()
                    .child(list)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .rounded(theme.radius)
                            .bg(palette::stage())
                            .child(v_flex().id(("filter-details", self.selected)).size_full().child(details.p_5()).overflow_y_scrollbar()),
                    ),
            )
    }
}

// ---------- Añadir una entrada ----------

/// Aplicaciones abiertas, sin repetir y en orden. Bloquea: fuera del hilo de la interfaz.
pub fn open_apps() -> Vec<String> {
    let mut apps: Vec<String> = devices::list_shareable().windows.into_iter().map(|w| w.app).collect();
    apps.sort_by_key(|app| app.to_lowercase());
    apps.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    apps
}

struct SourcePicker {
    main: WeakEntity<MainView>,
    /// `None` mientras se buscan.
    apps: Option<Vec<String>>,
    _task: Task<()>,
}

pub fn open_picker(_: &mut MainView, window: &mut Window, cx: &mut Context<MainView>) {
    let main = cx.entity().downgrade();
    let picker = cx.new(|cx| {
        let load = cx.background_spawn(async { open_apps() });
        let task = cx.spawn(async move |this: WeakEntity<SourcePicker>, cx| {
            let apps = load.await;
            this.update(cx, |this, cx| {
                this.apps = Some(apps);
                cx.notify();
            })
            .ok();
        });
        SourcePicker { main, apps: None, _task: task }
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(tr("Añadir audio", "Add audio")).w(px(460.)).child(picker.clone())
    });
}

impl Render for SourcePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let mics = self.main.upgrade().map(|m| m.read(cx).mics.clone()).unwrap_or_default();
        let title = |text: &'static str| div().pt_2().px_1().text_xs().font_semibold().text_color(muted).child(text);
        let item = |id: ElementId, icon: &'static str, name: String, kind: ExtraAudioKind| {
            let main = self.main.clone();
            h_flex()
                .id(id)
                .h(px(32.))
                .px_2()
                .gap_2()
                .rounded(theme.radius)
                .text_sm()
                .cursor_pointer()
                .hover(|s| s.bg(palette::row_hover()))
                .child(lucide(icon).small())
                .child(div().min_w_0().truncate().child(name.clone()))
                .on_click(move |_, window, cx| {
                    main.update(cx, |m, cx| m.add_extra_audio(name.clone(), kind.clone(), cx)).ok();
                    window.close_dialog(cx);
                })
        };
        let apps = self.apps.iter().flatten().enumerate().map(|(ix, app)| {
            item(("app-audio", ix).into(), "volume-2", app.clone(), ExtraAudioKind::App { process: app.clone() })
        });
        let devices = mics.iter().enumerate().map(|(ix, mic)| {
            item(("mic-audio", ix).into(), "mic", mic.name.clone(), ExtraAudioKind::Device { device: mic.id.clone() })
        });
        v_flex()
            .gap_2()
            .child(
                v_flex()
                    .max_h(px(420.))
                    .child(title(tr("Aplicaciones abiertas", "Open apps")))
                    .when(self.apps.is_none(), |el| el.child(div().px_2().text_sm().text_color(muted).child(tr("Buscando…", "Searching…"))))
                    .children(apps)
                    .child(title(tr("Micrófonos y entradas", "Microphones and inputs")))
                    .children(devices)
                    .overflow_y_scrollbar(),
            )
            .child(div().text_xs().text_color(muted).child(tr(
                "Una aplicación también suena en «Audio del sistema»: silencia ese canal si quieres controlarlas por separado.",
                "An app also plays in “System audio”: mute that channel if you want to control them separately.",
            )))
    }
}
