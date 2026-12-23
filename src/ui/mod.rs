//! Interfaz GPUI: arranque de la app, tema, recursos y utilidades compartidas.

mod about;
mod accounts;
mod audio_filters;
mod clipboard;
mod dialogs;
mod gpu;
mod history;
mod kick;
mod main_view;
mod measured;
mod meters;
mod package;
mod preview_image;
mod settings;
mod sounds;
mod chat;
mod chat_window;
mod live_panel;
mod twitch;
mod update;
mod viewers;
mod youtube;
#[cfg(test)]
mod mouse_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod ui_tests;

use crate::config::{Config, Platform};
use crate::i18n::tr;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, StyledExt as _, Theme, ThemeMode, TitleBar};
use gpui_kit::*;
use std::borrow::Cow;
use std::path::PathBuf;
use std::rc::Rc;

actions!(
    signalframe,
    [
        Quit, ShowAbout, OpenSettings, ToggleStream, ToggleRecord, DeleteSelected, NudgeLeft, NudgeRight, NudgeUp, NudgeDown,
        Scene1, Scene2, Scene3, Scene4, Scene5, Scene6, Scene7, Scene8, Scene9, Undo, Redo, CopyItem, PasteItem,
        ToggleChatPanel, ChatZoomIn, ChatZoomOut, ChatZoomReset, CloseChatWindow, CheckForUpdates
    ]
);

/// Iconos propios (SVG estilo Lucide) que complementan el set incluido en gpui-kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppIcon {
    Monitor,
    Window,
    Camera,
    Image,
    Type,
    Lock,
    Unlock,
    Volume,
    VolumeOff,
    MicOff,
    Radio,
    Record,
    Pencil,
    Layers,
    Timer,
    Play,
    Pause,
    RotateCcw,
    Film,
    MessageSquare,
    MessagesSquare,
    Send,
    LogIn,
    Wrench,
    BadgeCheck,
    MonitorUp,
    Blend,
    Smartphone,
    Megaphone,
    Gift,
    Users,
    Flame,
    Sparkles,
    Star,
}

impl AppIcon {
    fn path(self) -> &'static str {
        match self {
            AppIcon::Monitor => "signalframe/monitor.svg",
            AppIcon::Window => "signalframe/window.svg",
            AppIcon::Camera => "signalframe/camera.svg",
            AppIcon::Image => "signalframe/image.svg",
            AppIcon::Type => "signalframe/type.svg",
            AppIcon::Lock => "signalframe/lock.svg",
            AppIcon::Unlock => "signalframe/unlock.svg",
            AppIcon::Volume => "signalframe/volume.svg",
            AppIcon::VolumeOff => "signalframe/volume-off.svg",
            AppIcon::MicOff => "signalframe/mic-off.svg",
            AppIcon::Radio => "signalframe/radio.svg",
            AppIcon::Record => "signalframe/record.svg",
            AppIcon::Pencil => "signalframe/pencil.svg",
            AppIcon::Layers => "signalframe/layers.svg",
            AppIcon::Timer => "signalframe/timer.svg",
            AppIcon::Play => "signalframe/play.svg",
            AppIcon::Pause => "signalframe/pause.svg",
            AppIcon::RotateCcw => "signalframe/rotate-ccw.svg",
            AppIcon::Film => "signalframe/film.svg",
            AppIcon::MessageSquare => "signalframe/message-square.svg",
            AppIcon::MessagesSquare => "signalframe/messages-square.svg",
            AppIcon::Send => "signalframe/send.svg",
            AppIcon::LogIn => "signalframe/log-in.svg",
            AppIcon::Wrench => "signalframe/wrench.svg",
            AppIcon::BadgeCheck => "signalframe/badge-check.svg",
            AppIcon::MonitorUp => "signalframe/monitor-up.svg",
            AppIcon::Blend => "signalframe/blend.svg",
            AppIcon::Smartphone => "signalframe/smartphone.svg",
            AppIcon::Megaphone => "signalframe/megaphone.svg",
            AppIcon::Gift => "signalframe/gift.svg",
            AppIcon::Users => "signalframe/users.svg",
            AppIcon::Flame => "signalframe/flame.svg",
            AppIcon::Sparkles => "signalframe/sparkles.svg",
            AppIcon::Star => "signalframe/star.svg",
        }
    }

    pub fn icon(self) -> Icon {
        Icon::default().path(self.path())
    }
}

macro_rules! embedded_icons {
    ($($name:literal),* $(,)?) => {
        &[$((concat!("signalframe/", $name, ".svg"),
            include_bytes!(concat!("../../resources/icons/", $name, ".svg")) as &[u8])),*]
    };
}

const ICONS: &[(&str, &[u8])] = embedded_icons![
    "monitor", "window", "camera", "image", "type", "lock", "unlock", "volume", "volume-off", "mic-off",
    "radio", "record", "pencil", "layers", "timer", "play", "pause", "rotate-ccw",
    "film", "message-square", "messages-square", "send", "log-in", "wrench", "badge-check", "monitor-up", "blend", "smartphone",
    "megaphone", "gift", "users", "flame", "sparkles", "star", "twitch",
];

/// Logos oficiales a color (Simple Icons, CC0). Se pintan con `img()`, que
/// respeta los colores del SVG; `svg()` sólo admite un color.
const PLATFORM_LOGOS: &[(&str, &[u8])] = &[
    ("signalframe/platforms/youtube.svg", include_bytes!("../../resources/platforms/youtube.svg")),
    ("signalframe/platforms/twitch.svg", include_bytes!("../../resources/platforms/twitch.svg")),
    ("signalframe/platforms/kick.svg", include_bytes!("../../resources/platforms/kick.svg")),
    ("signalframe/platforms/instagram.svg", include_bytes!("../../resources/platforms/instagram.svg")),
    ("signalframe/platforms/tiktok.svg", include_bytes!("../../resources/platforms/tiktok.svg")),
    ("signalframe/platforms/x.svg", include_bytes!("../../resources/platforms/x.svg")),
    ("signalframe/platforms/facebook.svg", include_bytes!("../../resources/platforms/facebook.svg")),
    ("signalframe/platforms/linkedin.svg", include_bytes!("../../resources/platforms/linkedin.svg")),
];

/// Morado de Twitch.
pub const TWITCH_PURPLE: u32 = 0x9146FF;

/// Icono de Lucide incluido en la app (`icons/<name>.svg`).
pub fn lucide(name: &'static str) -> Icon {
    Icon::default().path(SharedString::from(format!("icons/{name}.svg")))
}

/// Logo de Twitch de un solo color (el del texto), como los demás iconos: el
/// contorno con los ojos (el logo a color, como máscara, sale macizo).
pub fn twitch_glyph() -> Icon {
    Icon::default().path("signalframe/twitch.svg")
}

/// Logo de la plataforma a 18 px. RTMP personalizado usa un icono genérico.
pub fn platform_logo(platform: Platform, muted: Hsla) -> AnyElement {
    platform_logo_sized(platform, 18., muted)
}

pub fn platform_logo_sized(platform: Platform, size: f32, muted: Hsla) -> AnyElement {
    let path = match platform {
        Platform::YouTube => "signalframe/platforms/youtube.svg",
        Platform::Twitch => "signalframe/platforms/twitch.svg",
        Platform::Kick => "signalframe/platforms/kick.svg",
        Platform::Instagram => "signalframe/platforms/instagram.svg",
        Platform::TikTok => "signalframe/platforms/tiktok.svg",
        Platform::X => "signalframe/platforms/x.svg",
        Platform::Facebook => "signalframe/platforms/facebook.svg",
        Platform::LinkedIn => "signalframe/platforms/linkedin.svg",
        Platform::Custom => {
            return div()
                .flex()
                .flex_none()
                .size(px(size))
                .items_center()
                .justify_center()
                .child(AppIcon::Radio.icon().small().text_color(muted))
                .into_any_element();
        }
    };
    img(path).flex_none().size(px(size)).into_any_element()
}

/// Recursos de gpui-kit más los iconos propios incrustados en el binario.
struct AppAssets;

// Los de Lucide que gpui-kit no incluye de serie: uno que falte aquí no se ve
// (lo comprueba `every_icon_is_bundled`).
gpui_kit::assets::icon_assets!(ExtraIcons, [ALargeSmall, CircleStop, Funnel, Gamepad2, Headphones, Keyboard, Music, Pin, SquareArrowOutUpRight, Volume2]);

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = ICONS.iter().chain(PLATFORM_LOGOS).find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}

/// Colores propios que no forman parte del tema de componentes. Negros para el
/// fondo y las secciones, blanco para controles y selección, rojo de la marca
/// para lo importante y grises para hover y texto secundario.
pub mod palette {
    use gpui_kit::{Hsla, rgb};

    // Sólo tres grises sobre el negro del área de trabajo, cada uno escrito aquí
    // una vez; el tema y la app los reutilizan.

    /// Toda superficie: ventana, barras, paneles, diálogos y menús.
    pub fn panel() -> Hsla {
        rgb(0x0C0C0C).into()
    }
    /// Relleno de elementos y hover.
    pub fn row_hover() -> Hsla {
        rgb(0x1F1F1F).into()
    }
    /// Bordes, divisores y pulsado.
    pub fn border() -> Hsla {
        rgb(0x242424).into()
    }
    /// Rojo de texto e indicadores sobre negro (en directo, errores, saturación).
    pub fn live() -> Hsla {
        rgb(0xFF3B47).into()
    }
    /// Rojo sólido de los botones importantes, con texto blanco encima (4,7:1).
    pub fn brand() -> Hsla {
        rgb(0xE50B16).into()
    }
    pub fn brand_pressed() -> Hsla {
        rgb(0x8E050C).into()
    }
    pub fn ok() -> Hsla {
        rgb(0xF5F5F5).into()
    }
    pub fn warn() -> Hsla {
        rgb(0xFF9BA1).into()
    }
    pub fn row_selected() -> Hsla {
        rgb(0xF5F5F5).into()
    }
    /// Texto e iconos sobre blanco.
    pub fn on_selected() -> Hsla {
        rgb(0x0A0A0A).into()
    }
    /// Texto secundario sobre blanco.
    pub fn on_selected_muted() -> Hsla {
        rgb(0x525252).into()
    }
    pub fn stage() -> Hsla {
        rgb(0x000000).into()
    }
    pub fn accent() -> Hsla {
        rgb(0xF5F5F5).into()
    }
}

/// Botón secundario blanco, con el texto negro en seminegrita.
pub trait White {
    fn white(self) -> Self;
}

impl White for Button {
    fn white(self) -> Self {
        self.secondary().font_semibold()
    }
}

/// Botón secundario: blanco con texto negro. Deshabilitado se apaga a contorno,
/// para que no parezca pulsable.
pub fn white_button(button: Button, disabled: bool) -> Button {
    let button = if disabled { button.outline() } else { button.secondary() };
    button.font_semibold().disabled(disabled)
}

fn apply_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |t| {
        let white: Hsla = palette::accent();
        let black: Hsla = palette::on_selected();
        let white_hover: Hsla = rgb(0xDCDCDC).into();
        let white_active: Hsla = rgb(0xC4C4C4).into();

        t.background = palette::panel();
        t.foreground = rgb(0xF5F5F5).into();
        t.border = palette::border();
        t.input = palette::border();
        t.muted = palette::row_hover();
        t.muted_foreground = rgb(0xA3A3A3).into();
        t.popover = palette::panel();
        t.popover_foreground = t.foreground;
        t.title_bar = palette::panel();
        t.title_bar_border = t.border;

        t.primary = white;
        t.primary_hover = white_hover;
        t.primary_active = white_active;
        t.primary_foreground = black;
        t.button_primary = white;
        t.button_primary_hover = white_hover;
        t.button_primary_active = white_active;
        t.button_primary_foreground = black;
        t.button_secondary = white;
        t.button_secondary_hover = white_hover;
        t.button_secondary_active = white_active;
        t.button_secondary_foreground = black;
        t.button_danger = palette::brand();
        t.button_danger_hover = rgb(0xFF1F2A).into();
        t.button_danger_active = palette::brand_pressed();
        t.button_danger_foreground = gpui_kit::white();
        t.danger = palette::live();
        t.danger_hover = rgb(0xFF5A64).into();
        t.danger_active = palette::brand();

        // Grises de hover: botones fantasma, menús y listas.
        t.secondary = palette::row_hover();
        t.secondary_hover = palette::row_hover();
        t.secondary_active = palette::border();
        t.secondary_foreground = t.foreground;
        t.accent = palette::row_hover();
        t.accent_foreground = t.foreground;

        // Interruptores, niveles y foco.
        t.switch = rgb(0x6B6B6B).into();
        t.switch_thumb = black;
        t.slider_bar = white;
        t.slider_thumb = white;
        t.ring = t.muted_foreground;
        t.caret = white;
        t.link = white;
        t.link_hover = white_hover;
        t.link_active = white_active;
        t.selection = palette::brand().opacity(0.45);

        t.radius = px(6.);
        t.radius_lg = px(10.);
        t.font_size = px(13.);
    });
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("alt-f4", Quit, None),
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("ctrl-shift-s", ToggleStream, None),
        KeyBinding::new("ctrl-shift-r", ToggleRecord, None),
        KeyBinding::new("ctrl-1", Scene1, None),
        KeyBinding::new("ctrl-2", Scene2, None),
        KeyBinding::new("ctrl-3", Scene3, None),
        KeyBinding::new("ctrl-4", Scene4, None),
        KeyBinding::new("ctrl-5", Scene5, None),
        KeyBinding::new("ctrl-6", Scene6, None),
        KeyBinding::new("ctrl-7", Scene7, None),
        KeyBinding::new("ctrl-8", Scene8, None),
        KeyBinding::new("ctrl-9", Scene9, None),
        // En teclados donde «+» va con mayúsculas, Ctrl+= también agranda.
        KeyBinding::new("ctrl-+", ChatZoomIn, None),
        KeyBinding::new("ctrl-=", ChatZoomIn, None),
        KeyBinding::new("ctrl--", ChatZoomOut, None),
        KeyBinding::new("ctrl-0", ChatZoomReset, None),
        // En la ventana del chat cierra esa ventana, no la app.
        KeyBinding::new("alt-f4", CloseChatWindow, Some("ChatWindow")),
        KeyBinding::new("backspace", DeleteSelected, Some("SignalFrame")),
        KeyBinding::new("delete", DeleteSelected, Some("SignalFrame")),
        KeyBinding::new("left", NudgeLeft, Some("SignalFrame")),
        KeyBinding::new("right", NudgeRight, Some("SignalFrame")),
        KeyBinding::new("up", NudgeUp, Some("SignalFrame")),
        KeyBinding::new("down", NudgeDown, Some("SignalFrame")),
        // En el contexto de la ventana principal: dentro de un campo de texto
        // ganan los atajos propios del campo (deshacer texto, copiar texto).
        KeyBinding::new("ctrl-z", Undo, Some("SignalFrame")),
        KeyBinding::new("ctrl-shift-z", Redo, Some("SignalFrame")),
        KeyBinding::new("ctrl-y", Redo, Some("SignalFrame")),
        KeyBinding::new("ctrl-c", CopyItem, Some("SignalFrame")),
        KeyBinding::new("ctrl-v", PasteItem, Some("SignalFrame")),
    ]);
}

/// Menús de la app, en el idioma actual (se rehacen al cambiarlo).
pub fn set_menus(cx: &mut App) {
    cx.set_menus([
        Menu::new("SignalFrame").items([
            MenuItem::action(tr("Acerca de SignalFrame", "About SignalFrame"), ShowAbout),
            MenuItem::action(tr("Buscar actualizaciones…", "Check for Updates…"), CheckForUpdates),
            MenuItem::separator(),
            MenuItem::action(tr("Ajustes…", "Settings…"), OpenSettings),
            MenuItem::separator(),
            MenuItem::action(tr("Salir de SignalFrame", "Quit SignalFrame"), Quit),
        ]),
        Menu::new(tr("Edición", "Edit")).items([
            MenuItem::action(tr("Deshacer", "Undo"), Undo),
            MenuItem::action(tr("Rehacer", "Redo"), Redo),
            MenuItem::separator(),
            MenuItem::action(tr("Copiar escena o fuente", "Copy Scene or Source"), CopyItem),
            MenuItem::action(tr("Pegar", "Paste"), PasteItem),
        ]),
        Menu::new(tr("Emisión", "Stream")).items([
            MenuItem::action(tr("Iniciar / detener transmisión", "Start / Stop Streaming"), ToggleStream),
            MenuItem::action(tr("Iniciar / detener grabación", "Start / Stop Recording"), ToggleRecord),
            MenuItem::separator(),
            MenuItem::action(tr("Mostrar / ocultar panel de chat", "Show / Hide Chat Panel"), ToggleChatPanel),
        ]),
    ]);
}

/// Ventana con la barra de título propia. El título no se pinta, pero es el que
/// enseñan la barra de tareas, Alt+Tab y los lectores de pantalla.
fn window_options(title: &'static str) -> WindowOptions {
    let titlebar = TitlebarOptions { title: Some(title.into()), ..TitleBar::title_bar_options() };
    WindowOptions { titlebar: Some(titlebar), ..TitleBar::window_options() }
}

pub fn run() {
    gpui_kit::application().with_assets(AppAssets).with_quit_mode(QuitMode::LastWindowClosed).run(
        |cx: &mut App| {
            gpui_kit::init(cx);
            apply_theme(cx);
            bind_keys(cx);
            // El idioma del sistema antes de cargar: una configuración nueva crea
            // su escena por defecto con el nombre en ese idioma.
            crate::i18n::apply(crate::i18n::Language::System);
            let config = Config::load();
            crate::i18n::apply(config.ui.language);
            set_menus(cx);
            let bounds = Bounds::centered(None, size(px(1320.), px(860.)), cx);
            let opened = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1040.), px(640.))),
                    ..window_options("SignalFrame")
                },
                cx,
                |window, cx| cx.new(|cx| main_view::Shell::new(config, window, cx)),
            );
            if let Err(error) = opened {
                eprintln!("{}", trf!("No se pudo abrir la ventana: {error:#}", "Could not open the window: {error:#}"));
                cx.quit();
                return;
            }
            cx.activate(true);
        },
    );
}

/// Cifras de ancho fijo (OpenType `tnum`): un contador que cambia no mueve lo
/// que tiene al lado.
pub fn tabular_figures() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}

/// Texto que ocupa al menos el ancho de `template` (más si no cabe), para que
/// la barra de estado no baile cuando cambian las cifras. Con
/// [`tabular_figures`], basta con que la plantilla tenga tantos dígitos como el
/// valor más largo esperado.
pub fn steady(text: impl Into<SharedString>, template: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .whitespace_nowrap()
        // Sin alto ni pintura: sólo aporta su ancho.
        .child(div().h_0().overflow_hidden().child(template))
        .child(text.into())
}

/// Desplegable para elegir un valor de `options` (texto, valor), con `current`
/// marcado. Deshabilitado no abre menú.
pub fn dropdown<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    options: Vec<(SharedString, T)>,
    current: T,
    disabled: bool,
    on_pick: impl Fn(T, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let label = options.iter().find(|(_, v)| *v == current).map(|(l, _)| l.clone()).unwrap_or_else(|| "—".into());
    let button = Button::new(id).outline().small().label(label).dropdown_caret(true);
    if disabled {
        return button.disabled(true).into_any_element();
    }
    // El menú se rehace cada vez que se abre: sus opciones comparten el callback.
    let on_pick = Rc::new(on_pick);
    button
        .dropdown_menu(move |mut menu, _, _| {
            for (label, value) in options.iter().cloned() {
                let on_pick = on_pick.clone();
                let checked = value == current;
                menu = menu.item(
                    PopupMenuItem::new(label).checked(checked).on_click(move |_, window, cx| on_pick(value.clone(), window, cx)),
                );
            }
            menu
        })
        .into_any_element()
}

/// Pide un archivo (o, con `directory`, una carpeta) con el diálogo de macOS.
/// `None` si se cancela.
pub fn pick_path(cx: &App, directory: bool, prompt: &'static str) -> impl Future<Output = Option<PathBuf>> + use<> {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: !directory,
        directories: directory,
        multiple: false,
        prompt: Some(prompt.into()),
    });
    async move { paths.await.ok()?.ok()??.into_iter().next() }
}

/// "01:02:03"
pub fn format_clock(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
}

pub fn format_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= 1024.0 * MB { format!("{:.2} GB", b / (1024.0 * MB)) } else { format!("{:.1} MB", b / MB) }
}

pub use crate::config::parse_hex_color;

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn formats() {
        assert_eq!(format_clock(3723), "01:02:03");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.00 GB");
    }

    /// Todo `lucide("…")` del código tiene que estar dentro del programa.
    #[core::prelude::v1::test]
    fn every_icon_is_bundled() {
        fn visit(dir: &std::path::Path, names: &mut std::collections::BTreeSet<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    visit(&path, names);
                } else if let Ok(code) = std::fs::read_to_string(&path) {
                    for call in code.split("lucide(").skip(1) {
                        let args = call.split(')').next().unwrap_or_default();
                        names.extend(args.split('"').skip(1).step_by(2).filter(|n| !n.is_empty() && *n != "…").map(str::to_owned));
                    }
                }
            }
        }
        let mut names = std::collections::BTreeSet::new();
        visit(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui"), &mut names);
        assert!(names.len() > 10, "{names:?}");
        let missing: Vec<_> = names
            .iter()
            .filter(|name| !matches!(AppAssets.load(&format!("icons/{name}.svg")), Ok(Some(_))))
            .collect();
        assert!(missing.is_empty(), "sin incluir: {missing:?}");
    }

    #[core::prelude::v1::test]
    fn windows_have_a_name_for_the_taskbar() {
        let titlebar = window_options("SignalFrame").titlebar.expect("barra propia");
        assert_eq!(titlebar.title.as_deref(), Some("SignalFrame"));
        assert!(titlebar.appears_transparent, "la barra la pinta la app");
    }
}
