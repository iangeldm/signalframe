//! Máscara de la persona (quitar el fondo).
//!
//! En macOS la daba Vision en el Neural Engine. En Windows se hará con un
//! modelo de segmentación (ONNX Runtime + DirectML); mientras no esté, la
//! máscara no llega y la fuente se ve con su fondo.

use crate::cv::PixelBuffer;

/// Segmentador de personas para una secuencia de frames (un solo hilo).
pub struct PersonSegmenter {
    _fast: bool,
}

impl PersonSegmenter {
    /// `fast`: calidad «rápida» (la mitad de gasto) en vez de «equilibrada».
    pub fn new(fast: bool) -> Self {
        Self { _fast: fast }
    }

    /// Máscara (un componente de 8 bits) de la persona en `frame`.
    pub fn segment(&self, _frame: &PixelBuffer) -> Result<Option<PixelBuffer>, String> {
        Err("La segmentación de personas aún no está disponible en Windows".into())
    }
}
