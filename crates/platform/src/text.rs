//! Texto con DirectWrite: fuentes del sistema (el `NSFont` de la versión de
//! macOS) y líneas listas para dibujar desde cualquier hilo.
//!
//! Equivalencias de las fuentes de Apple:
//! - SF Pro (sistema) → Segoe UI Variable (Windows 11) o Segoe UI.
//! - SF Mono / Menlo → Cascadia Mono o Consolas.
//! - New York (serif) → Sitka Text o Cambria.
//! - SF Rounded → Nunito si está instalada, o Bahnschrift.

use std::sync::OnceLock;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_DRAW_TEXT_OPTIONS_NONE, ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::PCWSTR;

/// Peso de fuente con la escala de AppKit (0 = normal, 0,4 = negrita…).
pub type NSFontWeight = f64;

/// Diseño de la fuente del sistema.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontDesign {
    Default,
    Monospaced,
    Rounded,
    Serif,
}

struct Writer {
    factory: IDWriteFactory,
    families: Vec<String>,
}

// SAFETY: la fábrica compartida de DirectWrite es libre de hilos.
unsafe impl Send for Writer {}
// SAFETY: ver `Send`.
unsafe impl Sync for Writer {}

fn writer() -> Option<&'static Writer> {
    static W: OnceLock<Option<Writer>> = OnceLock::new();
    W.get_or_init(|| {
        crate::com::ensure();
        // SAFETY: fábrica compartida del sistema; la colección del sistema se
        // recorre sólo para leer los nombres de familia.
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
            let mut collection = None;
            factory.GetSystemFontCollection(&mut collection, false).ok()?;
            let mut families = Vec::new();
            if let Some(collection) = collection {
                for i in 0..collection.GetFontFamilyCount() {
                    let Ok(family) = collection.GetFontFamily(i) else { continue };
                    let Ok(names) = family.GetFamilyNames() else { continue };
                    let Ok(len) = names.GetStringLength(0) else { continue };
                    let mut buf = vec![0u16; len as usize + 1];
                    if names.GetString(0, &mut buf).is_ok() {
                        families.push(crate::from_wide(&buf));
                    }
                }
            }
            Some(Writer { factory, families })
        }
    })
    .as_ref()
}

/// La primera familia instalada de `candidates` (o la última si ninguna).
fn family(candidates: &[&'static str]) -> &'static str {
    let installed = writer().map(|w| &w.families);
    candidates
        .iter()
        .copied()
        .find(|name| installed.is_some_and(|f| f.iter().any(|i| i.eq_ignore_ascii_case(name))))
        .unwrap_or(candidates[candidates.len() - 1])
}

fn design_family(design: FontDesign) -> &'static str {
    static CACHE: OnceLock<[&'static str; 4]> = OnceLock::new();
    let names = CACHE.get_or_init(|| {
        [
            family(&["Segoe UI Variable Display", "Segoe UI"]),
            family(&["Cascadia Mono", "Consolas"]),
            family(&["Nunito", "Arial Rounded MT Bold", "Bahnschrift"]),
            family(&["Sitka Text", "Cambria", "Georgia"]),
        ]
    });
    match design {
        FontDesign::Default => names[0],
        FontDesign::Monospaced => names[1],
        FontDesign::Rounded => names[2],
        FontDesign::Serif => names[3],
    }
}

/// Fuente del sistema con tamaño, peso y diseño.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    design: FontDesign,
    /// Peso de DirectWrite (100–950).
    weight: i32,
    size: f64,
    tabular: bool,
}

fn dwrite_weight(weight: NSFontWeight) -> i32 {
    // Puntos de AppKit → DirectWrite.
    match weight {
        w if w >= 0.56 => 900,
        w if w >= 0.35 => 700,
        w if w >= 0.27 => 600,
        w if w >= 0.12 => 500,
        w if w <= -0.5 => 200,
        w if w <= -0.2 => 300,
        _ => 400,
    }
}

impl Font {
    pub fn system(size: f64, weight: NSFontWeight) -> Self {
        Self { design: FontDesign::Default, weight: dwrite_weight(weight), size: clamp_size(size), tabular: false }
    }

    pub fn bold_system(size: f64) -> Self {
        Self { design: FontDesign::Default, weight: 700, size: clamp_size(size), tabular: false }
    }

    /// Con cifras de ancho fijo.
    pub fn monospaced_digit(size: f64, weight: NSFontWeight) -> Self {
        Self { tabular: true, ..Self::system(size, weight) }
    }

    pub fn monospaced(size: f64, weight: NSFontWeight) -> Self {
        Self { design: FontDesign::Monospaced, ..Self::system(size, weight) }
    }

    /// La misma fuente con otro diseño.
    pub fn with_design(&self, design: &FontDesign) -> Self {
        Self { design: *design, ..self.clone() }
    }

    /// La misma fuente con cifras tabulares.
    pub fn with_tabular_digits(&self) -> Self {
        Self { tabular: true, ..self.clone() }
    }

    pub fn size(&self) -> f64 {
        self.size
    }

    /// Nombre de la familia y el peso (distinto para cada diseño).
    pub fn name(&self) -> String {
        format!("{}-{}", design_family(self.design), self.weight)
    }

    fn format(&self) -> Option<IDWriteTextFormat> {
        let w = writer()?;
        let family = crate::wide(design_family(self.design));
        let locale = crate::wide("es-es");
        // SAFETY: nombres terminados en nulo que viven durante la llamada.
        unsafe {
            let format = w
                .factory
                .CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT(self.weight),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    self.size as f32,
                    PCWSTR(locale.as_ptr()),
                )
                .ok()?;
            let _ = format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            Some(format)
        }
    }
}

fn clamp_size(size: f64) -> f64 {
    if size.is_finite() { size.clamp(1.0, 4000.0) } else { 13.0 }
}

/// Fuente para `Line` (la `LineFont` de Core Text de la versión de macOS).
#[derive(Clone, Debug, PartialEq)]
pub struct LineFont(pub Font);

impl LineFont {
    pub fn system(size: f64, bold: bool, design: Option<&FontDesign>) -> Option<Self> {
        let font = if bold { Font::bold_system(size) } else { Font::system(size, 0.0) };
        Some(Self(design.map_or(font.clone(), |d| font.with_design(d))))
    }
}

impl std::ops::Deref for LineFont {
    type Target = Font;
    fn deref(&self) -> &Font {
        &self.0
    }
}

impl AsRef<Font> for Font {
    fn as_ref(&self) -> &Font {
        self
    }
}

impl AsRef<Font> for LineFont {
    fn as_ref(&self) -> &Font {
        &self.0
    }
}

/// Una línea de texto de DirectWrite, lista para dibujar desde cualquier hilo.
pub struct Line {
    layout: IDWriteTextLayout,
    color: D2D1_COLOR_F,
    pub width: f64,
    pub height: f64,
    /// De la parte de arriba de la caja a la línea base.
    pub ascent: f64,
}

// SAFETY: el diseño de texto no se modifica tras crearlo; DirectWrite permite
// leerlo (medirlo y dibujarlo) desde otro hilo.
unsafe impl Send for Line {}
// SAFETY: ver `Send`.
unsafe impl Sync for Line {}

impl Line {
    /// `text` en el color sRGB `rgb` (0xRRGGBB). Los saltos de línea parten la
    /// caja en varias líneas (como el generador de texto de CoreImage).
    pub fn new(text: &str, font: &impl AsRef<Font>, rgb: u32) -> Option<Self> {
        let font = font.as_ref();
        let w = writer()?;
        let format = font.format()?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        let channel = |shift: u32| ((rgb >> shift) & 0xFF) as f32 / 255.0;
        // SAFETY: texto y formato válidos; salidas locales.
        unsafe {
            let layout = w.factory.CreateTextLayout(&wide, &format, 100_000.0, 100_000.0).ok()?;
            if font.tabular {
                let typography = w.factory.CreateTypography().ok()?;
                let _ = typography.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                    parameter: 1,
                });
                let _ = layout.SetTypography(&typography, DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 });
            }
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics).ok()?;
            let mut lines = [DWRITE_LINE_METRICS::default(); 1];
            let mut count = 0u32;
            let _ = layout.GetLineMetrics(Some(&mut lines), &mut count);
            Some(Self {
                layout,
                color: D2D1_COLOR_F { r: channel(16), g: channel(8), b: channel(0), a: 1.0 },
                width: metrics.widthIncludingTrailingWhitespace as f64,
                height: (metrics.height as f64).ceil(),
                ascent: lines[0].baseline as f64,
            })
        }
    }

    /// Dibuja la caja con su esquina superior izquierda en (`x`, `top`).
    pub(crate) fn draw(&self, target: &ID2D1RenderTarget, x: f32, top: f32) {
        // SAFETY: destino en dibujo y diseño válido; el pincel es local.
        unsafe {
            let Ok(brush) = target.CreateSolidColorBrush(&self.color, None) else { return };
            let origin = windows_numerics::Vector2 { X: x, Y: top };
            // Los emojis en color sólo se pueden pedir en un `ID2D1DeviceContext`.
            let options = if windows::core::Interface::cast::<windows::Win32::Graphics::Direct2D::ID2D1DeviceContext>(target).is_ok() {
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT
            } else {
                D2D1_DRAW_TEXT_OPTIONS_NONE
            };
            target.DrawTextLayout(origin, &self.layout, &brush, options);
        }
    }
}
