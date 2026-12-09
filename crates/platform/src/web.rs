//! Página web fuera de pantalla con instantáneas (la fuente «Navegador»).
//!
//! En macOS era un `WKWebView` en una ventana oculta. En Windows será un
//! WebView2 con un controlador de composición capturado con
//! Windows.Graphics.Capture; mientras no esté, la página no da imagen.

use crate::cg::CGImage;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Página cargada fuera de pantalla.
pub struct WebPage {
    terminated: Arc<AtomicBool>,
    on_snapshot: Box<dyn Fn(Option<CGImage>) + Send>,
}

impl WebPage {
    /// Crea la página (sin cargar nada) de `size` puntos. `user_script` se
    /// inyecta al final de cada documento. `on_snapshot` recibe cada instantánea.
    pub fn open(_size: (f64, f64), _user_script: Option<&str>, on_snapshot: impl Fn(Option<CGImage>) + Send + 'static) -> Self {
        Self { terminated: Arc::new(AtomicBool::new(false)), on_snapshot: Box::new(on_snapshot) }
    }

    /// Bandera activada cuando el proceso de la página termina inesperadamente.
    pub fn terminated_flag(&self) -> Arc<AtomicBool> {
        self.terminated.clone()
    }

    /// Carga `url`. `false` si no es válida.
    pub fn load(&self, url: &str) -> bool {
        url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://")
    }

    /// Despierta o duerme la página.
    pub fn set_awake(&self, _awake: bool) {}

    /// Pide una instantánea; llega a `on_snapshot`.
    pub fn snapshot(&self) {
        (self.on_snapshot)(None);
    }

    /// Detiene la carga y cierra la página (lo mismo que soltarla).
    pub fn close(self) {}
}
