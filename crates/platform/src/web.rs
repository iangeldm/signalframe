//! Página web fuera de pantalla para la fuente «Navegador» (el `WKWebView`
//! de la versión de macOS).
//!
//! Cada página es un WebView2 con un controlador de composición: dibuja en un
//! visual de Windows.UI.Composition que se captura con Windows.Graphics.Capture
//! a texturas BGRA con alfa (fondo transparente) del dispositivo compartido.
//! WebView2 sólo se puede usar desde el hilo STA que lo creó: todas las páginas
//! viven en un hilo propio con su bucle de mensajes, y los métodos de `WebPage`
//! le mandan el trabajo.

use crate::cv::{BufferPool, ColorMatrix, PixelBuffer, kCVPixelFormatType_32BGRA};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, OnceLock};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2CompositionControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ProcessFailedEventHandler,
};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::UI::Composition::{Compositor, ContainerVisual, Visual};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, ID3D11Texture2D};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, MSG, PostThreadMessageW, TranslateMessage, WM_APP,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{Interface, PCWSTR};

const WAKE: u32 = WM_APP + 0x4d;

type Job = Box<dyn FnOnce(&mut WebState) + Send>;

/// Hilo de las páginas.
struct WebThread {
    jobs: Mutex<Sender<Job>>,
    thread: u32,
}

/// Lo que vive en el hilo de las páginas.
struct WebState {
    compositor: Compositor,
    environment: ICoreWebView2Environment,
    pages: HashMap<u64, PageImpl>,
}

fn web_thread() -> Option<&'static WebThread> {
    static THREAD: OnceLock<Option<WebThread>> = OnceLock::new();
    THREAD
        .get_or_init(|| {
            let (tx, rx) = channel::<Job>();
            let (ready_tx, ready_rx) = channel::<Option<u32>>();
            std::thread::Builder::new()
                .name("signalframe-web".into())
                .spawn(move || run(rx, ready_tx))
                .ok()?;
            let thread = ready_rx.recv().ok()??;
            Some(WebThread { jobs: Mutex::new(tx), thread })
        })
        .as_ref()
}

fn post(job: impl FnOnce(&mut WebState) + Send + 'static) {
    let Some(thread) = web_thread() else { return };
    if thread.jobs.lock().send(Box::new(job)).is_ok() {
        // SAFETY: despierta el bucle de mensajes del hilo de las páginas.
        unsafe {
            let _ = PostThreadMessageW(thread.thread, WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

fn environment() -> Result<ICoreWebView2Environment, String> {
    let options = CoreWebView2EnvironmentOptions::default();
    // Fuera de pantalla Chromium pararía temporizadores y animaciones, y no
    // reproduciría vídeo ni audio sin un gesto del usuario. La GPU en el
    // proceso del navegador ahorra el ir y venir con el proceso de GPU: con un
    // overlay animado, ~30 % menos de CPU (con vídeo también). Probado y
    // descartado `--disable-gpu-compositing`: casi duplica el gasto con vídeo.
    // SAFETY: escribe la cadena de opciones antes de pasarlas a WebView2.
    unsafe {
        options.set_additional_browser_arguments(
            "--autoplay-policy=no-user-gesture-required --disable-background-timer-throttling \
             --disable-renderer-backgrounding --disable-backgrounding-occluded-windows \
             --disable-features=CalculateNativeWinOcclusion --in-process-gpu"
                .into(),
        );
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let folder = dirs_data().map(|d| crate::wide(&d.to_string_lossy()));
    let (tx, rx) = channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            // SAFETY: carpeta terminada en nulo (o nula) y opciones válidas durante la llamada.
            unsafe {
                CreateCoreWebView2EnvironmentWithOptions(
                    PCWSTR::null(),
                    folder.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())),
                    &options,
                    &handler,
                )
                .map_err(webview2_com::Error::WindowsError)
            }
        }),
        Box::new(move |code, environment| {
            code?;
            let _ = tx.send(environment);
            Ok(())
        }),
    )
    .map_err(|e| format!("{e:?}"))?;
    rx.recv().ok().flatten().ok_or_else(|| "WebView2 no está instalado".into())
}

/// Carpeta de datos de WebView2 (`%LOCALAPPDATA%\SignalFrame\WebView2`).
fn dirs_data() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("SignalFrame").join("WebView2"))
}

fn run(jobs: Receiver<Job>, ready: Sender<Option<u32>>) {
    // SAFETY: inicialización del hilo (STA) y de su cola de despacho; el bucle
    // de mensajes atiende WebView2 y las órdenes de los demás hilos.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        let Ok(_queue) = CreateDispatcherQueueController(options) else {
            let _ = ready.send(None);
            return;
        };
        let Ok(compositor) = Compositor::new() else {
            let _ = ready.send(None);
            return;
        };
        let environment = match environment() {
            Ok(environment) => environment,
            Err(e) => {
                log::warn!("Fuente de navegador: no se pudo iniciar WebView2: {e}");
                let _ = ready.send(None);
                return;
            }
        };
        let mut state = WebState { compositor, environment, pages: HashMap::new() };
        let _ = ready.send(Some(GetCurrentThreadId()));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WAKE && msg.hwnd.is_invalid() {
                while let Ok(job) = jobs.try_recv() {
                    crate::from_system(|| job(&mut state));
                }
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Una página abierta (vive en el hilo de las páginas).
struct PageImpl {
    window: HWND,
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    _visual: ContainerVisual,
    capture: Option<(GraphicsCaptureSession, Direct3D11CaptureFramePool)>,
}

impl PageImpl {
    fn open(state: &WebState, size: (u32, u32), interval_hns: i64, script: Option<String>, shared: Arc<Shared>) -> Result<Self, String> {
        let err = |e: windows::core::Error| e.to_string();
        let class = crate::wide("STATIC");
        // SAFETY: ventana emergente oculta (nunca se muestra) que sólo sirve de
        // padre al navegador; los objetos de WebView2 se crean en este hilo.
        unsafe {
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                PCWSTR(class.as_ptr()),
                PCWSTR::null(),
                WS_POPUP,
                -32000,
                -32000,
                size.0 as i32,
                size.1 as i32,
                None,
                None,
                None,
                None,
            )
            .map_err(err)?;
            let environment3: ICoreWebView2Environment3 = state.environment.cast().map_err(err)?;
            let (tx, rx) = channel();
            CreateCoreWebView2CompositionControllerCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| {
                    environment3
                        .CreateCoreWebView2CompositionController(window, &handler)
                        .map_err(webview2_com::Error::WindowsError)
                }),
                Box::new(move |code, controller| {
                    code?;
                    let _ = tx.send(controller);
                    Ok(())
                }),
            )
            .map_err(|e| format!("{e:?}"))?;
            let composition = rx.recv().ok().flatten().ok_or("sin controlador")?;
            let controller: ICoreWebView2Controller = composition.cast().map_err(err)?;
            let visual = state.compositor.CreateContainerVisual().map_err(err)?;
            visual
                .SetSize(windows_numerics::Vector2 { X: size.0 as f32, Y: size.1 as f32 })
                .map_err(err)?;
            composition.SetRootVisualTarget(&visual.cast::<windows::core::IUnknown>().map_err(err)?).map_err(err)?;
            controller.SetBounds(RECT { left: 0, top: 0, right: size.0 as i32, bottom: size.1 as i32 }).map_err(err)?;
            controller.SetIsVisible(true).map_err(err)?;
            // Un píxel por punto (como la instantánea a 1× de macOS) y fondo transparente.
            if let Ok(c3) = controller.cast::<ICoreWebView2Controller3>() {
                let _ = c3.SetShouldDetectMonitorScaleChanges(false);
                let _ = c3.SetRasterizationScale(1.0);
            }
            if let Ok(c2) = controller.cast::<ICoreWebView2Controller2>() {
                let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 0, R: 0, G: 0, B: 0 });
            }
            let webview = controller.CoreWebView2().map_err(err)?;
            let mut pid = 0u32;
            if webview.BrowserProcessId(&mut pid).is_ok() && pid != 0 {
                BROWSER_PID.store(pid, Ordering::Release);
            }
            if let Ok(settings) = webview.Settings() {
                let _ = settings.SetAreDefaultContextMenusEnabled(false);
                let _ = settings.SetIsStatusBarEnabled(false);
                let _ = settings.SetAreDevToolsEnabled(false);
            }
            if let Some(source) = script {
                // Al final del documento, como el `WKUserScript` de macOS.
                let wrapped = format!(
                    "(function(){{var run=function(){{{source}}};\
                     if(document.readyState==='loading'){{document.addEventListener('DOMContentLoaded',run);}}else{{run();}}}})();"
                );
                let wide = crate::wide(&wrapped);
                let _ = webview.AddScriptToExecuteOnDocumentCreated(PCWSTR(wide.as_ptr()), None);
            }
            let terminated = shared.terminated.clone();
            let handler = ProcessFailedEventHandler::create(Box::new(move |_, _| {
                terminated.store(true, Ordering::Release);
                Ok(())
            }));
            let mut token = Default::default();
            let _ = webview.add_ProcessFailed(&handler, &mut token);
            let capture = start_capture(&visual, size, interval_hns, shared);
            if capture.is_none() {
                log::warn!("Fuente de navegador: no se pudo capturar la página");
            }
            Ok(Self { window, controller, webview, _visual: visual, capture })
        }
    }
}

impl Drop for PageImpl {
    fn drop(&mut self) {
        if let Some((session, pool)) = self.capture.take() {
            let _ = session.Close();
            let _ = pool.Close();
        }
        // SAFETY: objetos propios de este hilo; la ventana se destruye después del navegador.
        unsafe {
            let blank = crate::wide("about:blank");
            let _ = self.webview.Navigate(PCWSTR(blank.as_ptr()));
            let _ = self.controller.Close();
            let _ = DestroyWindow(self.window);
        }
    }
}

/// Lo que comparten la página (en su hilo), la captura y `WebPage`.
struct Shared {
    terminated: Arc<AtomicBool>,
    latest: Mutex<Option<PixelBuffer>>,
    pool: Mutex<Option<BufferPool>>,
}

fn start_capture(visual: &ContainerVisual, size: (u32, u32), interval_hns: i64, shared: Arc<Shared>) -> Option<(GraphicsCaptureSession, Direct3D11CaptureFramePool)> {
    let device = crate::gfx::Device::shared()?;
    let winrt = crate::capture_win::winrt_device(&device)?;
    let item = GraphicsCaptureItem::CreateFromVisual(&visual.cast::<Visual>().ok()?).ok()?;
    let item_size = windows::Graphics::SizeInt32 { Width: size.0 as i32, Height: size.1 as i32 };
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item_size).ok()?;
    let session = pool.CreateCaptureSession(&item).ok()?;
    let _ = session.SetIsCursorCaptureEnabled(false);
    let _ = session.SetIsBorderRequired(false);
    // Sólo los frames que pide la fuente (la página se dibuja al refresco de la pantalla).
    crate::capture_win::limit_updates(&session, interval_hns);
    let arrived = TypedEventHandler::<Direct3D11CaptureFramePool, windows::core::IInspectable>::new(move |pool, _| {
        let Some(pool) = pool.as_ref() else { return Ok(()) };
        let Ok(frame) = pool.TryGetNextFrame() else { return Ok(()) };
        let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
        // SAFETY: la superficie del frame es una textura D3D11 de nuestro dispositivo.
        let texture: ID3D11Texture2D = unsafe { access.GetInterface()? };
        let mut pools = shared.pool.lock();
        if pools.is_none() {
            *pools = BufferPool::new(size.0, size.1, kCVPixelFormatType_32BGRA, ColorMatrix::Bt709);
        }
        let Some(buffer) = pools.as_ref().and_then(BufferPool::next) else { return Ok(()) };
        drop(pools);
        if let Some((device, target)) = buffer.d3d() {
            let region = D3D11_BOX { left: 0, top: 0, front: 0, right: size.0, bottom: size.1, back: 1 };
            // SAFETY: recursos del mismo dispositivo; la región cabe en ambos.
            unsafe { device.context().CopySubresourceRegion(target, 0, 0, 0, 0, &texture, 0, Some(&region)) };
            *shared.latest.lock() = Some(buffer);
        }
        Ok(())
    });
    pool.FrameArrived(&arrived).ok()?;
    session.StartCapture().ok()?;
    Some((session, pool))
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Proceso principal del navegador de las páginas (0 hasta abrir la primera).
/// Todas comparten el mismo: su sonido sale de él o de sus hijos.
static BROWSER_PID: AtomicU32 = AtomicU32::new(0);

/// Sonido de las páginas web (de todas a la vez: comparten el proceso del
/// navegador), capturado en bucle del árbol de procesos del navegador. Como es
/// hijo de SignalFrame, el audio del sistema no lo incluye. Se para al soltarlo.
pub struct PageAudio {
    stop: Arc<AtomicBool>,
}

impl PageAudio {
    /// Entrega bloques float32 estéreo a `rate` Hz a `handler.audio`. Si el
    /// navegador aún no existe espera a que se abra una página, y si se
    /// relanza (otro proceso) sigue con el nuevo.
    pub fn start(rate: u32, handler: Arc<dyn crate::capture::SampleHandler>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        crate::process::spawn_detached("signalframe-web-audio", move || {
            crate::com::ensure();
            crate::process::set_thread_qos(crate::process::ThreadQos::UserInteractive);
            let mut warned = 0;
            while !thread_stop.load(Ordering::Acquire) {
                let pid = BROWSER_PID.load(Ordering::Acquire);
                if pid == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    continue;
                }
                let keep = || !thread_stop.load(Ordering::Acquire) && BROWSER_PID.load(Ordering::Acquire) == pid;
                if let Err(e) = crate::capture_win::process_tree_audio(pid, rate, &handler, &keep) {
                    if warned != pid {
                        log::warn!("Fuente de navegador: no se pudo capturar su audio: {e}");
                        warned = pid;
                    }
                    // Reintenta despacio mientras siga siendo el mismo navegador.
                    for _ in 0..20 {
                        if !keep() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
            }
        });
        Self { stop }
    }
}

impl Drop for PageAudio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// Página cargada fuera de pantalla.
pub struct WebPage {
    id: u64,
    shared: Arc<Shared>,
    blank: PixelBuffer,
    on_snapshot: Box<dyn Fn(Option<PixelBuffer>) + Send + Sync>,
}

impl WebPage {
    /// Crea la página (sin cargar nada) de `size` píxeles. `user_script` se
    /// inyecta al final de cada documento. `on_snapshot` recibe cada imagen
    /// pedida con `snapshot` (BGRA premultiplicado con alfa).
    pub fn open(
        (w, h): (f64, f64),
        fps: u32,
        user_script: Option<&str>,
        on_snapshot: impl Fn(Option<PixelBuffer>) + Send + Sync + 'static,
    ) -> Self {
        let w = if w.is_finite() { w.clamp(1.0, 8192.0) as u32 } else { 1 };
        let h = if h.is_finite() { h.clamp(1.0, 8192.0) as u32 } else { 1 };
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let shared = Arc::new(Shared { terminated: Arc::new(AtomicBool::new(false)), latest: Mutex::new(None), pool: Mutex::new(None) });
        let blank = PixelBuffer::from_bytes(w as usize, h as usize, kCVPixelFormatType_32BGRA, ColorMatrix::Bt709, vec![0; w as usize * h as usize * 4])
            .expect("buffer transparente");
        let (script, page_shared) = (user_script.map(str::to_string), shared.clone());
        let interval_hns = 10_000_000 / i64::from(fps.clamp(1, 240));
        post(move |state| match PageImpl::open(state, (w, h), interval_hns, script, page_shared) {
            Ok(page) => {
                state.pages.insert(id, page);
            }
            Err(e) => log::warn!("Fuente de navegador: no se pudo abrir la página: {e}"),
        });
        if web_thread().is_none() {
            shared.terminated.store(true, Ordering::Release);
        }
        Self { id, shared, blank, on_snapshot: Box::new(on_snapshot) }
    }

    /// Bandera activada cuando el proceso de la página termina inesperadamente.
    pub fn terminated_flag(&self) -> Arc<AtomicBool> {
        self.shared.terminated.clone()
    }

    /// Carga `url`. `false` si no es válida.
    pub fn load(&self, url: &str) -> bool {
        let valid = ["http://", "https://", "file://", "about:", "data:"].iter().any(|p| url.starts_with(p));
        if !valid {
            return false;
        }
        let (id, url) = (self.id, url.to_string());
        post(move |state| {
            if let Some(page) = state.pages.get(&id) {
                let wide = crate::wide(&url);
                // SAFETY: URL terminada en nulo que vive durante la llamada.
                unsafe {
                    let _ = page.webview.Navigate(PCWSTR(wide.as_ptr()));
                }
            }
        });
        true
    }

    /// Despierta o duerme la página: dormida, el navegador la pausa y no consume.
    pub fn set_awake(&self, awake: bool) {
        let id = self.id;
        post(move |state| {
            if let Some(page) = state.pages.get(&id) {
                // SAFETY: controlador de este hilo.
                unsafe {
                    let _ = page.controller.SetIsVisible(awake);
                }
                if !awake && let Ok(webview3) = page.webview.cast::<ICoreWebView2_3>() {
                    // SAFETY: suspender sólo pide al navegador que congele la página.
                    unsafe {
                        let _ = webview3.TrySuspend(None);
                    }
                }
            }
        });
    }

    /// Entrega la última imagen de la página (transparente hasta que dibuja la
    /// primera) a `on_snapshot`. La misma imagen dos veces es el mismo buffer.
    pub fn snapshot(&self) {
        if self.shared.terminated.load(Ordering::Acquire) {
            (self.on_snapshot)(None);
            return;
        }
        let frame = self.shared.latest.lock().clone().unwrap_or_else(|| self.blank.clone());
        (self.on_snapshot)(Some(frame));
    }

    /// Detiene la carga y cierra la página (lo mismo que soltarla).
    pub fn close(self) {}
}

impl Drop for WebPage {
    fn drop(&mut self) {
        let id = self.id;
        post(move |state| drop(state.pages.remove(&id)));
    }
}
