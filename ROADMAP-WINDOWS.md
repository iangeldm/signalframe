# Roadmap del port a Windows

Documento para retomar el trabajo desde cero, sin el historial de la conversación.
Plan original y estado resumido: [`PLAN-WINDOWS.md`](PLAN-WINDOWS.md).

---

## 1. Contexto en 2 minutos

SignalFrame es una alternativa a OBS en Rust 2024 + GPUI (Zed). Era solo macOS: el motor usaba ScreenCaptureKit, AVFoundation, VideoToolbox, AudioToolbox, Metal, CoreImage/CoreGraphics/CoreText, Vision y WKWebView.

**Decisiones del usuario (no reabrir):**
- Solo Windows. El código de macOS se reemplaza, sin `#[cfg]` dobles.
- GPU: Direct3D 11 nativo. Codificación: Media Foundation (MFT hardware NVENC/QSV/AMF + AAC).
- Se quita AAC a 256 kbps; las configuraciones antiguas pasan a 192 kbps.
- El audio de la fuente de navegador debe ir al mezclador como entrada propia.
- Trabajo directo en `main`, un commit por bloque, con Conventional Commits.
- Prioridad: misma UI, mismas funciones y mismo rendimiento que en macOS.

**Estrategia del port:** `crates/platform` es la única capa `unsafe`. Expone **tipos con los mismos nombres que la versión de macOS** (`CMTime`, `CMSampleBuffer`, `PixelBuffer`, `BufferPool`, `CGRect`, `CGImage`, `CGContext`, `CFNumber`, `CompressionSession`, `kVTCompressionPropertyKey_*`…), pero son tipos propios de Rust respaldados por APIs de Windows. Así `src/` (con `#![forbid(unsafe_code)]`) conserva su lógica casi intacta.

**Commits hechos:** `56f39a1` (port base), `3bf6681` (escalado en GPU y audio del sistema sin el propio proceso), `67ebe59` (navegador con WebView2), `0675341` (recursos del .exe, scripts, docs y web).

**Verificado en el equipo del usuario** (Windows 11 26H2, RTX 4050 Laptop, Ryzen 7 7435HS):
- `cargo test --workspace`: pasan los 266.
- La app abre con la UI completa.
- `--selftest` compone, graba MP4 y valida HEVC/AAC con ffprobe.
- Pruebas ignoradas de captura de pantalla y de audio del sistema: OK.

---

## 2. Mapa del código (Windows)

### `crates/platform/src`

| Módulo | Qué hace | API de Windows |
|---|---|---|
| `lib.rs` | Utilidades comunes: `from_system_or` (catch_unwind), `wide`/`from_wide` y `autoreleasepool`, que en Windows no hace nada y se conserva por compatibilidad. | — |
| `com.rs` | `ensure()` (COM MTA por hilo) y `media_foundation()` (`MFStartup` una vez). | COM, MF |
| `gfx.rs` | `Device::shared()`: D3D11 en el adaptador 0, multihilo, `SIGNALFRAME_WARP=1` para usar WARP. `Texture` (vistas SRV/RTV; en NV12, R8 = luma y RG8 = croma), `Renderer` (pipeline de capas y reducción por bloques), `Pass::draw`, `Pending::wait`, `Scaler` (escalado NV12 con `ID3D11VideoProcessor`), `adapters()`. | D3D11, DXGI, D3DCompile |
| `cv.rs` | `PixelBuffer(Arc<Surface>)`: textura en la GPU y copia en CPU solo mientras se escribe. `BufferPool` reutiliza una superficie cuando `strong_count == 1`. `lock_read` lee la textura a memoria (solo para diagnóstico). `PixelBufferMut` sube a la GPU en `into_shared`. Constantes `kCVPixelFormatType_*` con los mismos FourCC. | D3D11 |
| `cm.rs` | `CMTime`, `CMTimeFlags`, `CMClock { origin: Instant }`, `CMSampleBuffer` (imagen, audio f32 o codificado), trait `SampleBufferExt`. | Rust puro |
| `cf.rs` | Bolsa de propiedades con forma de CoreFoundation (`CFNumber`, `CFBoolean`, `CFArray`, `CFDictionary`). | Rust puro |
| `consts.rs` | Claves `kVT*`/`kCV*` como `&'static CFString`, pesos `NSFontWeight*` y diseños de fuente. | — |
| `cg.rs` | Geometría CG, `CGImage` (BGRA premultiplicado), `CGContext` y `Bitmap::draw` (Direct2D sobre un mapa de bits WIC, y arriba como en CG). Sombra hecha a mano con 3 desenfoques de caja. `decode_image`/`load_image`/`image_size` (WIC), `displays()`, `display_names()`, `display_uuid` (= `\\.\DISPLAYn`). | D2D, WIC, GDI, DisplayConfig |
| `text.rs` | `Font` (el `NSFont` de macOS), `LineFont`, `Line` (DirectWrite, `tnum` para cifras tabulares, emojis en color). Familias: Segoe UI Variable, Cascadia Mono, Nunito→Bahnschrift, Sitka Text. | DirectWrite |
| `ci.rs` | `load`, `to_rgba`/`to_bgra` (NV12→RGB en CPU), `write_png` (crate `image`). | — |
| `capture.rs` + `capture_win.rs` | Misma API que en macOS (`ScreenStream`, `CaptureSession`, `fetch_shareable`, `list_devices`…). Ver la fila siguiente. | WGC, WASAPI, MF |
| `vt.rs` + `mf_encoder.rs` | `CompressionSession`: hilo dueño del MFT con un canal de órdenes. MFT asíncrono **sin bloquear**: `GetEvent(NO_WAIT)` más `recv_timeout(1ms)`, cola `queued` y contador `need_input`. Tras `DRAIN` se envía `START_OF_STREAM`. `fit()` escala en GPU frames de otro tamaño. Las propiedades VT se traducen a `ICodecAPI`. | MF, ICodecAPI |
| `nal.rs` | Annex B → AVCC y átomos `avcC`/`hvcC` (con tests). | Rust puro |
| `aac.rs` | `AacEncoder` con el MFT AAC (`CLSID 93AF0C51…`) y remuestreo lineal. Admite 96/128/160/192 kbps. | MF |
| `av.rs` | `Asset`/`Reader`: `IMFSourceReader` síncrono → NV12 en CPU → `PixelBuffer::from_bytes`; audio en f32. | MF |
| `web.rs` | `WebPage`: hilo STA `signalframe-web` con `DispatcherQueue` y `Compositor`. WebView2 `CompositionController` → `ContainerVisual` → WGC `CreateFromVisual` → BGRA con alfa. `snapshot()` entrega el último frame (el mismo buffer si no cambió). | WebView2, UI.Composition, WGC |
| `vision.rs` | **Stub**: `segment()` devuelve `Err`. | — |
| `input.rs` | `MouseButtonHook` con `WH_MOUSE_LL`. Numeración de botones de macOS: 2 = central, 3 = X1, 4 = X2. | Win32 |
| `process.rs` | `spawn_detached`, `set_thread_qos` (prioridad + EcoQoS desactivado), `Activity` (`PowerSetRequest`), `sysctl_*` emulados, `is_running`, `attach_console`, `run_message_loop`. | Win32 |
| `sys.rs` | `os()`, `cpu_name()`, `cores()`, `memory()`, `free_space()`, `preferred_languages()`, `power()`. | Registro, Win32 |
| `iokit.rs` | `accelerator_utilization(luid)`: contadores PDH `\GPU Engine(*engtype_3D)`. | PDH |
| `net.rs` | `poll_readable` (WSAPoll), para despertar el chat de Twitch. | WinSock |
| `shell.rs` | `open_url` (ShellExecute), `find_app`, `launch`. | Shell |

**Detalle de `capture_win.rs`:**
- Pantalla y ventana: WGC con `CreateFreeThreaded`. Cada frame se copia a un pool BGRA y se limita a `interval_hns`.
- Audio del sistema: WASAPI process loopback que excluye el árbol de procesos de SignalFrame (`process_loopback_client`). Si no se puede, cae a la salida predeterminada en bucle.
- Micrófono: WASAPI compartido con sondeo cada 5 ms.
- Cámara: `IMFSourceReader` síncrono → NV12 en CPU → `PixelBuffer::from_bytes`.
- Permisos: registro `CapabilityAccessManager`.

### `src/`, partes tocadas por el port

| Archivo | Qué cambió |
|---|---|
| `engine/compositor.rs` | `GpuResources` (antes `MetalResources`), render con `gfx::Renderer` y shaders en `compositor/shaders.hlsl` (`include_str!`). Las tarjetas se dibujan con `paint_card(&mut CGContext)`. `with_text` (antes `appkit_text`) ya no bloquea nada. |
| `engine/compositor/{chat_feed,twitch_alerts}.rs` | Pasan a `Font`/`CGImage`. Los hilos usan `spawn_detached`. |
| `engine/browser.rs` | `on_page_thread` (hilo propio). Publica el `PixelBuffer` solo si cambia (comparando punteros). |
| `engine/{devices,gpu,enhanced,core,media,segment,recorder,video_encoder}.rs` | Cambios mínimos: `Renderer::Direct3D { name, luid }`, informe de hardware de Enhanced Broadcasting desde DXGI, `Activity::begin(bool, &str)`. |
| `twitch/chat.rs` | Pares TCP por loopback (`socket_pair`) en lugar de `UnixStream::pair`, y espera con `platform::net::poll_readable`. |
| `config.rs` | Rutas locales de Windows en el navegador, `temp_dir`, sin permisos 0o600, AAC hasta 192. |
| `main.rs` | `windows_subsystem` en release, `attach_console` para `--selftest`/`--import-obs`. |
| `ui/mod.rs` | Atajos `ctrl-` y `alt-f4`, sin `traffic_light_position`. |
| `ui/main_view.rs` | Menú «SignalFrame» con un dropdown en la barra de título, Helium en Windows, glifos ⌘ → `Ctrl+`. |
| `ui/preview_image.rs` | Preview temporal: NV12 → BGRA en CPU → `paint_image`, y `drop_image` del frame anterior. |
| `build.rs` | Incrusta `resources/windows/signalframe.rc` (icono y versión) con `embed-resource`, generando el `.rc` en `OUT_DIR`. |

---

## 3. Trampas conocidas (leer antes de tocar nada)

1. **`platform::` dentro de `src/ui/`** puede resolver al módulo `platform` de `gpui_kit::*`. En la UI escribe **`::platform::`**.
2. **Saltos de línea CRLF.** Los reemplazos multilínea con PowerShell `.Replace` fallan en silencio. Usa la herramienta Edit, o normaliza `\r\n` → `\n` antes de reemplazar.
3. **El alias `R` de PowerShell** es `Invoke-History`. No llames `R` a funciones.
4. **Disco casi lleno** (unos 2 GB libres). La grabación (y 4 pruebas que graban) se niega con < 2 GB libres (`recorder.rs`, `MIN_FREE_BYTES`): si fallan con «Queda poco espacio en el disco», es eso. `target/` llega a ~10 GB. Usa `CARGO_INCREMENTAL=0` y, si hace falta, borra `target/debug/incremental`.
5. **Manifiesto:** GPUI (`vendor/gpui-pre/resources/windows/gpui.rc`) ya incrusta uno (PPP por monitor, Common Controls v6). No añadas otro: el enlazador da `CVT1100` (recurso duplicado).
6. **MFT asíncrono:** nunca bloquees en `GetEvent(0)`, porque el cierre se queda colgado. Después de `DRAIN`, envía `MFT_MESSAGE_NOTIFY_START_OF_STREAM` o el MFT deja de pedir frames.
7. **Pruebas de codificador por hardware:** pueden fallar en paralelo (sesiones NVENC). Solas pasan siempre: `multitrack_end_to_end` y `encoders_emit_periodic_keyframes_in_media_time`.
8. **Ejecutar pruebas largas con tiempo límite:** `timeout 600 cargo test ...` desde Bash. Sin él, una prueba colgada bloquea la sesión.
9. **`--release`** compila los shaders de GPUI con `fxc.exe`. Está disponible en `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\`.
10. **`Device::shared()` usa el adaptador 0**, el mismo que GPUI. En portátiles híbridos puede ser la iGPU.

**Comandos útiles:**

```sh
cargo check --tests --message-format short
CARGO_INCREMENTAL=0 timeout 1200 cargo test --workspace
cargo test -p signalframe-platform -- --ignored --nocapture        # capturas reales (pantalla y audio del sistema)
./target/debug/signalframe.exe --selftest --secs 5 --snapshot out.png [--browser RUTA|URL] [--vertical] [--effects] [--chat 500] [--hevc]
SIGNALFRAME_DEBUG_ENCODER=1 ...                                    # traza del MFT en stderr
ffprobe -v error -show_entries stream=codec_name,width,height -of compact ARCHIVO.mp4
```

---

## 4. Roadmap pendiente, por prioridad

Cada punto indica el objetivo, los archivos, los pasos y cuándo se da por terminado.

### R1. Quitar el fondo (segmentación de personas) — ✅ hecho

**Implementado:** `vision.rs` con `ort` 2.0.0-rc.15 (ONNX Runtime enlazado estático, `DirectML.dll` junto al exe por `copy-dylibs`) y Robust Video Matting MobileNetV3 (GPL-3.0) incrustado con `include_bytes!`. El modelo se prepara con `scripts/convert-rvm.py` (ratio fijo 0,5 y dimensiones con nombre propio). La sesión se abre con `with_dimension_override` para el tamaño de entrada: **con formas dinámicas DirectML iba ~3 veces más lento y casi todo en CPU**. Entrada de 768 px de ancho (equilibrada) o 512 px (rápida) con la proporción del frame. Reducción en GPU con `gfx::Scaler` a BGRA. Estado recurrente en la GPU con `IoBinding`. La luma para `Matte` sale de la imagen reducida (`take_luma`), así que ya no se lee el frame entero. Sin DirectML cae a CPU.

**Medido** (RTX 4050, cámara 720p30, `--selftest --camera --remove-bg [--fast-cutout]`, media de 15 s): CPU 10,5 % sin recorte → 20,5 % con él (+10 puntos; antes de fijar formas, +25). **No llega al objetivo de <5 puntos**: lo que queda es coste fijo de ONNX Runtime/DirectML por frame (el modo rápido gasta casi lo mismo). Ideas: segmentar cada 2 frames a 60 fps, entrada en GPU sin pasar por CPU (`IoBinding` con un recurso D3D12 compartido), modelo fp16.

**Plan original (referencia):**

**Objetivo:** igualar a Vision de macOS. Máscara R8 de la persona por frame, a 30–60 fps, en la GPU.

**Archivos:** `crates/platform/src/vision.rs` (hoy un stub), `crates/platform/Cargo.toml`, `src/engine/segment.rs` (ya existe y no hay que tocarlo), `resources/models/`, `scripts/package.ps1`, y el texto de `src/ui/dialogs.rs` (≈ línea 1296).

**Pasos:**
1. Añadir `ort = { version = "2.0.0-rc", default-features = false, features = ["directml", "download-binaries"] }`. Comprobar que entra en disco y la licencia (MIT/Apache).
2. Elegir modelos y descargarlos a `resources/models/`:
   - `fast`: MediaPipe Selfie Segmentation landscape (Apache-2.0), entrada 256×144.
   - Equilibrada: otro modelo con mejores bordes, por ejemplo Robust Video Matting mobilenetv3 (GPL-3.0, compatible con la licencia del proyecto, pero es *recurrente*: hay que pasar los estados `r1..r4`).
   - Alternativa simple: MediaPipe también para la equilibrada, con más resolución.
   - Añadir licencia y atribución a `THIRD_PARTY_LICENSES.md`.
3. `PersonSegmenter::new(fast)`: crear una `ort::Session` con el proveedor DirectML y caer a CPU si no hay. Cargar el modelo desde un archivo junto al exe (`std::env::current_exe()` + `models/…`) o con `include_bytes!` (el binario pesa más).
4. `segment(frame)`:
   - Reducir en GPU al tamaño de entrada del modelo. Opción: `gfx::Scaler` o un pase propio a BGRA pequeño; si no, `ci::to_rgba` en CPU con muestreo.
   - Leer a CPU (unos 150 KB) y normalizar a f32 NCHW/NHWC según el modelo.
   - Ejecutar e interpretar la salida (0..1).
   - Devolver `PixelBuffer::from_bytes(w, h, kCVPixelFormatType_OneComponent8, …)`.
5. `segment.rs` ya suaviza la máscara en el tiempo (`Matte`) y la publica: no tocarlo. Su `sample_luma` usa `frame.lock_read()`, que es caro (lee todo el frame). Opción: un `lock_read_scaled` en `cv.rs` que reduzca antes en GPU.
6. Cambiar el texto de la UI («Recorta a la persona con un modelo en la GPU…») si cambia el comportamiento, y quitar del README «coming to the Windows version».
7. Empaquetado: copiar `onnxruntime.dll`, `DirectML.dll` y los modelos en `package.ps1`.

**Terminado cuando:**
- `--selftest --camera --remove-bg --snapshot` saca la persona sin fondo.
- Hay una prueba ignorada con una imagen de ejemplo.
- La CPU sube menos de 5 puntos a 1080p30.

### R2. Preview sin copias en la interfaz — ✅ hecho

**Implementado** (detalle en `vendor/gpui-pre-windows/MIDULIVE.md`): `gpui-pre-windows` copiado a `vendor/` y parcheado (`shared_surfaces.rs`); `SharedSurface` + `Window::paint_surface` en `vendor/gpui-pre`; `BufferPool::new_shared` (`D3D11_RESOURCE_MISC_SHARED`, handle legacy con `GetSharedHandle`, sin cerrar) para el preview; `preview_image.rs` usa `paint_surface` y vuelve a la imagen por CPU si `SHARED_SURFACE_FAILED` o `SIGNALFRAME_PREVIEW_CPU=1`. Se mantiene NV12 (shader YCbCr→RGB en GPUI) y no hace falta keyed mutex: `complete_render` ya espera a la GPU y el renderer retiene el `keep_alive` un frame más. **Medido:** perfil de demostración con cámara, CPU de la app 25,3 % → 11,6 %; colores idénticos al camino por CPU (±1).

**Plan original (referencia):**

**Objetivo:** dejar de leer a CPU cada frame del preview (`src/ui/preview_image.rs`). Que GPUI pinte una textura D3D11 compartida, como el `paint_surface` de macOS.

**Contexto:** GPUI en Windows es la crate **`gpui-pre-windows` 0.3.12, que no está en `vendor/`**. Su `directx_renderer.rs` tiene `draw_surfaces` vacío. `PaintSurface` y `Window::paint_surface` solo existen con `cfg(macos)`.

**Pasos:**
1. Copiar `~/.cargo/registry/src/*/gpui-pre-windows-0.3.12` a `vendor/gpui-pre-windows`. Añadir `gpui-pre-windows = { path = "vendor/gpui-pre-windows" }` a `[patch.crates-io]` y documentarlo en `vendor/gpui-pre/MIDULIVE.md`.
2. `vendor/gpui-pre/src/scene.rs`: en `PaintSurface`, con `#[cfg(target_os = "windows")]`, añadir `pub surface: SharedSurface { id: u64, nt_handle: isize, width: u32, height: u32, keep_alive: Arc<dyn Any + Send + Sync> }`. Usar `isize` para no atar gpui-pre a la versión de `windows`.
3. `vendor/gpui-pre/src/window.rs` (≈ línea 5584): añadir `paint_surface` para Windows, copiando el de macOS.
4. `vendor/gpui-pre-windows/src/directx_renderer.rs`:
   - Implementar `draw_surfaces`: `ID3D11Device1::OpenSharedResource1(handle)` con caché por `id`, desalojando lo que lleve unos 60 frames sin usarse.
   - Usar un `IDXGIKeyedMutex` con `AcquireSync(0, 4 ms)`.
   - Añadir un pipeline nuevo en `shaders.hlsl`: el vertex shader de los sprites más un pixel shader BGRA.
   - Subir `scene.surfaces` en `upload_scene_buffers`.
5. `crates/platform/src/cv.rs`: crear `BufferPool::new_shared(...)` con `MiscFlags = SHARED_NTHANDLE | SHARED_KEYEDMUTEX`, una ring de 3 texturas, y `PixelBuffer::shared_handle()` con `IDXGIResource1::CreateSharedHandle`.
6. El compositor dibuja el preview **en BGRA**: el HLSL ya admite `modes.z == 0` en `to_target`.
   - Añadir `Target::PreviewBgra` o cambiar `preview_buffer`.
   - Ajustar las pruebas `preview_tests` que esperan NV12 en el preview.
   - Envolver el dibujo con el keyed mutex.
7. `ui/main_view.rs` (≈ línea 2480): `window.paint_surface(rect, frame.shared_surface())`. Mantener `preview_image.rs` como reserva automática si falla la apertura (por ejemplo, en portátiles híbridos con adaptadores distintos).

**Terminado cuando:**
- La CPU del preview a 60 fps baja de forma medible (ver «CPU» en la barra de estado).
- No hay parpadeos ni desgarros.
- Las pruebas de la UI pasan.

### R3. Audio de las fuentes de navegador al mezclador — ✅ hecho

**Implementado:** `web::PageAudio` (hilo `signalframe-web-audio`) captura con `process_tree_audio` (loopback INCLUDE) el PID de `ICoreWebView2::BrowserProcessId`, y sigue al navegador si se relanza. Todas las páginas comparten ese proceso, así que es **una sola entrada** del mezclador (`Inner::browser_audio` en `core.rs`), que se crea mientras haya alguna captura de navegador y suena si alguna fuente de navegador visible no tiene `BrowserSource::muted`. `muted` no forma parte de la `CaptureKey` (no reabre la página). La salida local de la página no se silencia. Verificado: una página con un tono de 1 kHz por WebAudio aparece en el MP4 de `--selftest --browser` a −13,6 dB RMS.

**Plan original (referencia):**


**Problema:** el loopback del sistema excluye el árbol de procesos de SignalFrame, y WebView2 es hijo suyo. El audio de una página suena por los altavoces pero no entra en la emisión. En macOS sí entraba, porque WebKit corría en otro proceso.

**Pasos:**
1. En `web.rs`, sacar `webview.BrowserProcessId()` (`ICoreWebView2::BrowserProcessId`).
2. Crear un cliente de loopback de proceso en **modo INCLUDE** (`PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE`) para ese PID, reutilizando `process_loopback_client`: añadir parámetros `(pid, include)`.
3. Exponer en `WebPage` un `set_audio(handler: Arc<dyn SampleHandler>)` o un canal, y arrancar el hilo `audio_loop` con ese cliente.
4. Motor:
   - `src/engine/browser.rs` y `src/engine/audio.rs`: crear un `AudioInput` por fuente de navegador, igual que hace `media.rs` con los vídeos (ver cómo registra su entrada en el mezclador: `Mixer.media`).
   - Respetar el volumen y el silencio de la fuente si existen en `config.rs` (`BrowserSource`); si no existen, añadir el control en la UI siguiendo el patrón de los vídeos.
5. Opcional: silenciar la salida local de la página (`ICoreWebView2_8::put_IsMuted`) y dejarla solo en el mezclador, como OBS («Control audio via OBS»). Consultar al usuario.

**Terminado cuando:** un overlay con sonido (alerta de Streamlabs) se oye en el MP4 grabado y se ve en el medidor del mezclador.

### R4. Cámaras y vídeos de archivo sin pasar por CPU — ✅ hecho (salvo el paso 3)

**Implementado:** `mf_gpu.rs` (`GpuFrames`): `IMFDXGIDeviceManager` sobre `Device::shared()`, `MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS` y `MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING`; cada muestra se copia en la GPU (`CopySubresourceRegion` desde `IMFDXGIBuffer`) a un pool NV12 propio. Si la muestra no trae textura, se usa la copia por memoria de siempre; `SIGNALFRAME_MF_CPU=1` la fuerza. Los vídeos con `MF_MT_VIDEO_ROTATION` se giran con `gfx::Scaler::rotated` (`VideoProcessorSetStreamRotation`), también por el camino de CPU. `Asset::missing_video_codec` y aviso en la UI al añadir un vídeo sin decodificador (HEVC/AV1/VP9 de Microsoft Store); el lector devuelve el mismo motivo. Prueba ignorada `av::tests::phone_videos_come_out_upright` con `tests/data/phone-rotated.mp4`.

**Medido** (`--selftest`, media de 15 s): vídeo H.264 1080p30, CPU 68,6 % → 14,1 %; cámara 720p, 10,5 % → 8,0 %. Probados giros de +90 y −90 y HEVC.

**Pendiente:** paso 3 (cámara con `IMFSourceReaderCallback` asíncrono). Hoy `ReadSample` bloquea como mucho un intervalo de frame, así que parar la cámara tarda ≤ 33 ms.

**Plan original (referencia):**

**Archivos:** `capture_win.rs` (`camera_loop`) y `av.rs`.

**Pasos:**
1. Crear el `IMFSourceReader` con `MF_SOURCE_READER_D3D_MANAGER` (un `IMFDXGIDeviceManager` sobre `Device::shared()`), `MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS = 1` y `MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING = 1`.
2. Cada muestra trae un `IMFDXGIBuffer`. Con `GetResource` → `ID3D11Texture2D` y `GetSubresourceIndex`, copiar con `CopySubresourceRegion` a un `BufferPool` NV12. Usar `PixelBuffer::from_texture`, que existe y aún no se usa.
3. Cámara: pasar al modo asíncrono (`IMFSourceReaderCallback`) para no bloquear y poder pararla al momento.
4. Vídeos girados (`MF_MT_VIDEO_ROTATION`): girar con un pase del compositor o con `ID3D11VideoProcessor` (`VideoProcessorSetStreamRotation`). `obs_import.rs` ya lee el giro de `video_geometry()`.
5. Mensajes de códecs: si falla la apertura con HEVC/AV1/VP9 sin la extensión de Microsoft Store, mostrar un error claro en `dialogs.rs`.

**Terminado cuando:** una cámara 1080p60 no gasta CPU por copias y un MP4 vertical de móvil se ve derecho.

### R5. Detalles de paridad pequeños

1. **Fuente redondeada:**
   - Incluir Nunito (OFL) en `resources/fonts/` y registrarla en `text.rs` con `IDWriteFactory5::CreateInMemoryFontFileLoader` y `CreateFontSetBuilder` para una colección propia.
   - En `Font::format` pasar esa colección cuando el diseño sea `Rounded`.
   - La prueba `countdown_fonts_are_distinct` ya pasa; comprobar visualmente.
2. ✅ **Identificador estable de pantalla** (hecho: `display_uuid` = `monitorDevicePath`; los uuid `\\.\DISPLAYn` guardados antes se buscan por id y `sync_display` los actualiza; prueba ignorada `cg::tests::display_uuids_are_monitor_paths`). Plan original: en `cg.rs`, `display_uuid` debería ser `monitorDevicePath` (de `DISPLAYCONFIG_TARGET_DEVICE_NAME`), no `\\.\DISPLAYn`. `src/engine/capture.rs` (`DisplayRef`) ya resuelve por uuid.
3. **Bordes de WGC en Windows 10** (pendiente: necesita la feature `Security_Authorization_AppCapabilityAccess` de `windows`, que recompila el crate entero, ~400 MB en `target/`; y no hay un Windows 10 para comprobarlo): `SetIsBorderRequired(false)` necesita antes `GraphicsCaptureAccess::RequestAccessAsync(Borderless)`. Llamarlo una vez al arrancar la captura.
4. ✅ **Frecuencia de captura** (hecho: `limit_updates` pone `SetMinUpdateInterval` 3 ms por debajo del intervalo, también al cambiar los fps; el filtro por tiempo sigue mandando). Plan original: en Windows 11 24H2+, usar `GraphicsCaptureSession::SetMinUpdateInterval` además del filtro por tiempo.
5. **Estado térmico:** hoy siempre es `Nominal`. Opción: `PowerRegisterForEffectivePowerModeNotifications` para el modo «Mejor batería».
6. ✅ **Ajustes → botones del ratón** (hecho de otra forma: `has_permission()` es `false` sólo si `SetWindowsHookExW` falló, así el aviso «reinicia SignalFrame» tiene sentido). Plan original: el aviso de «permiso» ya no aplica (`has_permission()` siempre es `true`). Se puede quitar el bloque `missing_permission` de `ui/settings.rs`.
7. ✅ **`name_from_unique_id`** (hecho: los ids `{…}` de WASAPI se nombran con `IMMDeviceEnumerator::GetDevice`, que conoce también los desconectados). Plan original: solo entiende IDs `AppleUSBAudioEngine:`. Los IDs de WASAPI (`{0.0.1.00000000}.{guid}`) no llevan nombre; guardar el nombre en la configuración al elegir el dispositivo o consultarlo con `IMMDeviceEnumerator::GetDevice`. Las pruebas de `ui/mouse_tests.rs` usan IDs de Apple como datos de prueba (inofensivo).
8. **Avisos `dead_code`:** `cv::PixelBuffer::from_texture` (se usará en R4), `gfx::Texture::resource`, `mf_encoder::Command` y `gpu::Thermal::Fair`. Limpiar al cerrar R4/R5.
9. ✅ **Importación de OBS** (hecho: `wasapi_*`, `monitor_capture` por `monitor_id`, `window_capture`/`game_capture` con `título:clase:exe`, `game_capture` a pantalla completa → pantalla principal, `dshow_input` emparejada con el id de Media Foundation por la parte antes de `#{`, `text_gdiplus*`; prueba `imports_obs_sources_from_windows`; `app_running` usa `count_running("signalframe.exe")`). Plan original: añadir los IDs de fuente de OBS para Windows (`monitor_capture`, `window_capture`, `game_capture`→ventana, `dshow_input`, `wasapi_input_capture`, `wasapi_output_capture`, `wasapi_process_output_capture`, `text_gdiplus*`). Conservar los de macOS y añadir una prueba con un `basic/scenes/*.json` de Windows. Revisar el bloque ≈ líneas 676–703 (mapeo de IDs) y `pgrep` ≈ 1155, que debe pasar a `platform::process::is_running("obs64.exe")`. **No se ha revisado aún.**

### R6. Release y CI

1. ✅ **Compilación `--release`** (hecho el 2026-12-09: 17,5 min desde cero, exe de 68 MB, zip de 42 MB con `DirectML.dll`; subsistema GUI sin consola, icono y versión correctos; `--selftest` en release con cámara, recorte, vídeo girado, navegador con audio y HEVC, todo bien. Sin Client ID: `./scripts/package.ps1 -Local` hace un paquete de prueba que no inicia sesión en Twitch). Plan original: probarla con ≥ 6 GB libres (`cargo build --release`, LTO fat). Luego `./scripts/package.ps1` (necesita `SIGNALFRAME_TWITCH_CLIENT_ID` en `.env.local`) y comprobar el zip, el icono del exe y que arranca sin consola.
2. **Firma:** con un certificado, `SIGNALFRAME_SIGN_CERT` y `signtool` (ya contemplado en `package.ps1`).
3. **Workflow de pruebas en `windows-latest` con `SIGNALFRAME_WARP=1`:** antes hay que hacer que las pruebas de codificador por hardware **se salten** si `platform::vt::hardware_encoders(false)` está vacío (añadir un `fn hardware_or_skip()` en los tests de `video_encoder.rs`, `enhanced_session.rs` y `recorder.rs`).
4. ✅ **Licencias** (regeneradas con cargo-about 0.9.3; la sección del modelo y de ONNX Runtime vive en `scripts/licenses.hbs`). Plan original: regenerar `THIRD_PARTY_LICENSES.md` con `scripts/licenses.sh` (cargo-about; `about.toml` ya apunta a Windows). Entran nuevas dependencias: `windows`, `webview2-com`, `image`, `embed-resource`.
5. **Instalador (opcional):** Inno Setup o MSIX que compruebe el WebView2 Runtime (en Windows 10 puede faltar) y cree el acceso directo del menú Inicio.
6. ✅ **Tiempos de la web** (hecho: README y web con Windows frente a OBS 33. SignalFrame gasta **más CPU** que OBS (46 % frente a 32 %), la mitad de memoria y ~45 % menos GPU. La mitad de su CPU es el overlay de WebView2; `--in-process-gpu` la bajó de 52 a 46 %. Pendiente bajarla más: ver R8). Plan original: en `web/` y README, la tabla «Light by design» es de macOS (ya lo indica). Medir en Windows con `SIGNALFRAME_FRAME_TIMINGS=1` y actualizarla.

### R7. Robustez (después de R1–R4) — parcial

**Hecho:**
- **TDR:** `compositor_loop` comprueba `Compositor::device_lost()` en cada vuelta; si se perdió, prepara `GpuResources` y compositores nuevos, vacía salidas, escenas y preview, y rehace todas las capturas (`sync_captures`), que copian a texturas del dispositivo nuevo. Los codificadores se rehacen solos. Para probarlo sin resetear la GPU del sistema: `Device::simulate_loss()` y `--selftest --lose-gpu-at N` (con cámara y vídeo: ~1 s de tropiezo, el MP4 decodifica sin errores y las fuentes vuelven a Ok). **No se ha probado con un TDR real** (`dxcap -forcetdr` afecta a todo el sistema).
- **Salida de audio predeterminada:** el bucle del audio del sistema comprueba cada segundo el id de la salida predeterminada y, si cambia, termina con error y el motor lo reabre sobre la nueva. No se ha probado cambiando la salida en vivo.

**Pendiente:** hot-plug por notificaciones (hoy sondeo) y la prueba de larga duración con RTMP local.

**Plan original (referencia):**

- **Dispositivo perdido (TDR):** `Device::shared()` recrea si `is_lost()`, pero los `BufferPool` y `Renderer` existentes quedan inválidos. Revisar que el bucle `compositor_loop` (`engine/core.rs`) recree `GpuResources` al fallar `complete_render`, y que los codificadores vuelvan a crear la sesión (ya lo hacen con `INVALID_SESSION`).
- **Cambio de salida de audio predeterminada:** el loopback no sigue al dispositivo nuevo. Usar `IMMNotificationClient` o el `RENEW_AGE` existente en `devices.rs`.
- **Hot-plug de cámaras y micros:** hoy se detecta por sondeo (`device_connected` lista los dispositivos). Valorar `CM_Register_Notification`.
- **Prueba de larga duración:** `--selftest --secs 3600` con emisión a un servidor RTMP local (`docker run -p 1935:1935 alfg/nginx-rtmp`) para vigilar memoria y caídas.

---

## 5. Cómo retomar

1. Leer este archivo y [`PLAN-WINDOWS.md`](PLAN-WINDOWS.md).
2. `git log --oneline -6` para ver el estado.
3. `cargo check --tests` y la suite de pruebas para confirmar el punto de partida.
4. Elegir el siguiente punto: **R1** (función visible) o **R2** (rendimiento).
5. Al terminar cada punto: pruebas, `--selftest`, commit en `main` y actualizar la sección «Estado» de `PLAN-WINDOWS.md`.

### R8. CPU frente a OBS (medido el 2026-12-09)

Misma escena (pantalla 1080p, BRIO a 1080p30, micro y overlay web animado; NVENC H.264 10 Mbps a archivo): SignalFrame 46 % de un núcleo, OBS 33 32 %. Desglose de SignalFrame: WebView2 ~25 (proceso de GPU ~19 y render ~5), proceso principal ~17. Ideas:
- **Overlay:** WebView2 dibuja al refresco del monitor por composición. OBS usa CEF sin ventana con textura compartida y fps limitados. Opciones: CEF (pesa), o `ICoreWebView2` con un `requestAnimationFrame` limitado por script (riesgo: cambia el comportamiento de la página).
- **Proceso principal:** perfilar con ETW/WPR (`wpr -start CPU`) las ~17 % (captura WGC a 1080p30, compositor, codificador, audio).
- Script de medición reproducible: ver la sesión del 2026-12-09 (bench.ps1 mide el árbol de procesos; OBS con perfil y colección temporales, restaurando `user.ini`/`global.ini` y `.sentinel`). Convendría llevarlo a `scripts/bench.ps1`.
