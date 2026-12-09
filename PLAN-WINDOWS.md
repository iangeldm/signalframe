# Midulive → Windows port (D3D11 + Media Foundation)

## Context
Midulive (Rust 2024 + GPUI, OBS alternative: multi-RTMP, horizontal+vertical canvases, Twitch/YouTube chat+OAuth, MP4/FLV recording) is macOS-only: the whole media engine runs on Apple frameworks via `objc2-*` (ScreenCaptureKit, VideoToolbox, AudioToolbox, Metal, CoreImage/CoreGraphics/CoreText, Vision, WKWebView, AVFoundation). Goal: run on Windows with identical UI, features, behavior and performance.

User decisions:
- Direct3D 11 native GPU path; Media Foundation for H.264/HEVC (hardware MFTs NVENC/QSV/AMF) + AAC.
- Windows ONLY — macOS code replaced, no cfg dual-support. Work directly on `main`, one commit per phase.
- AAC 256 kbps dropped; configs with 256 migrate to 192 (MS AAC MFT max).
- Browser-source audio goes straight to the mixer as its own input (system-audio loopback excludes our process tree, incl. WebView2).
- Phased; each phase ends compiling + `cargo test` green + manual check.

## Architecture
- **`crates/platform`** stays the only `unsafe` layer (`src/` keeps `#![forbid(unsafe_code)]`). Drop all `objc2-*`, `block2`, `dispatch2`, `libc`; add `windows` 0.62 (same as `gpui-pre-windows` in Cargo.lock) with Win32 D3D11/DXGI/D2D/DWrite/WIC/MF/Audio/Power/Performance/WinRT Graphics.Capture features, `webview2-com`, `ort` (DirectML), `parking_lot`. Root: drop `objc2*`, `dispatch2`, `rustix`; add `polling`, `image`. `.cargo/config.toml`: `+crt-static`.
- **Platform crate exposes own types** with today's method names so engine diff stays small: `MediaTime` (replaces CMTime), `PixelFormat {Bgra, Nv12, R8}`, `VideoFrame`, `AudioChunk`, `PixelBuffer`/`BufferPool` (module still `cv`, so `engine/sys.rs` keeps compiling).
- **Shared frame** = `PixelBuffer(Arc<Surface>)`: D3D11 DEFAULT texture, SRV/RTV lazily created; pool reuses when `strong_count == 1` (CVPixelBufferPool semantics); encoder keeps buffers alive via `IMFTrackedSample`.
- **One D3D11 device** (`platform::gpu::Device::shared()`, adapter 0 like GPUI, `BGRA_SUPPORT|VIDEO_SUPPORT`, multithread-protected, `SetGPUThreadPriority(7)`, WARP fallback via `MIDULIVE_WARP=1`) shared by capture, compositor, encoders, segmentation, browser.
- **`platform::gfx`** safe GPU API (`Renderer`, `Frame`, `Pass::draw(&Uniforms, tex0, tex1, person)`, `reduce`, `submit→Pending::wait`) replaces `metal.rs` + Metal calls in `compositor.rs`. `Uniforms` layout identical (144 B). MSL `SHADERS` → `src/engine/compositor/shaders.hlsl` (`include_str!`, runtime `D3DCompile`). NV12 output via per-plane RTVs (R8 / R8G8), fallback `ID3D11VideoProcessorBlt`.
- **Preview zero-copy**: vendor patch. Copy `gpui-pre-windows` 0.3.12 → `vendor/gpui-pre-windows`, add to `[patch.crates-io]`, document in `vendor/gpui-pre/MIDULIVE.md`. Add `#[cfg(windows)] SharedSurface {id, nt_handle, size, format, keep_alive}` to `PaintSurface` (`vendor/gpui-pre/src/scene.rs`), `Window::paint_surface` for Windows (`window.rs`), implement `draw_surfaces` in `directx_renderer.rs` (`OpenSharedResource1` cached by id, keyed mutex `AcquireSync(0, 4ms)`, new surface HLSL pipeline). Preview pool: BGRA, `SHARED_NTHANDLE|SHARED_KEYEDMUTEX`, ring of 3. Auto fallback (logged): staging readback → `img(RenderImage)`.

## API mapping (macOS → Windows)
| Area | Windows |
|---|---|
| Screens/windows (SCK) | Windows.Graphics.Capture, free-threaded frame pool on our device, 1 GPU `CopyResource`; displays via `QueryDisplayConfig` monitorDevicePath → stable id; `EnumWindows` filtered (visible, not cloaked, not toolwindow); borderless via `RequestAccessAsync` |
| System audio | WASAPI process loopback excluding own tree (Win11/20348+); Win10 fallback endpoint loopback + warning; `IMMNotificationClient` re-activation |
| Mics | WASAPI shared event-driven, float32 48k stereo, endpoint IDs |
| Cameras | MF `IMFSourceReader` w/ D3D manager → NV12 DXGI buffers |
| Permissions | CapabilityAccessManager registry read; request → `ms-settings:privacy-webcam/microphone` |
| Media files (AVAssetReader) | MF SourceReader (NV12 + float PCM, rotation, seek) |
| VideoToolbox | async hardware MFT (`MFTEnumEx` by adapter LUID), `ICodecAPI` (rate control, GOP, B=0, low latency, CABAC, force key), software `MSH264EncoderMFT`; new pure-Rust `src/engine/nal.rs` Annex B → AVCC + `avcC`/`hvcC` |
| AudioToolbox AAC | `CLSID_AACMFTEncoder` (+ resampler DMO when rates differ) |
| CoreGraphics/CoreImage/CoreText | `platform::draw`: Direct2D WIC render target + DirectWrite + WIC decode; PNG via `image` |
| Fonts | SF→Segoe UI Variable, SF Mono/Menlo→Cascadia Mono (Consolas fallback), New York→Sitka Text, SF Rounded→bundled OFL rounded font (Nunito) via in-memory DWrite collection |
| WKWebView | WebView2 CompositionController on own STA thread, WGC `CreateFromVisual` frames, transparent bg, user scripts, anti-throttling flags; audio routed to mixer |
| Vision segmentation | `ort` + DirectML, MediaPipe selfie-seg (fast) / RVM mobilenetv3 (balanced) in `resources/models/` |
| CGEventTap | `WH_MOUSE_LL` hook thread, same button numbering, swallows assigned buttons |
| process/QoS/Activity | `GetProcessTimes`, `PrivateWorkingSetSize`, MMCSS, EcoQoS off, `PowerCreateRequest/PowerSetRequest` |
| IOKit GPU %, thermal | PDH `GPU Engine` counters by LUID; `GetSystemPowerStatus` + effective power mode; `ms-settings:batterysaver` |
| statvfs / NSLocale / logs | `GetDiskFreeSpaceExW` / `GetUserPreferredUILanguages` / `%LOCALAPPDATA%\Midulive\Logs` |
| Twitch chat wakeup (UnixStream+rustix poll) | `polling::Poller` + `notify()` |
| Enhanced Broadcasting | DXGI adapter vendor/device/VRAM/driver, Windows OS info, map NVENC/AMF/QSV encoder types |

## Phases
**P0 — compiles on Windows, full UI, stubs.** New platform module skeleton with final signatures (stubs except process/sysinfo/locale/free_space/queue/time). Engine: replace objc2/dispatch2/CMTime/kCV with platform types; remove autoreleasepool; `gfx` returns None → existing `Renderer::Failed` path. `main.rs` (drop Malloc re-exec + sysctl, `windows_subsystem` + `AttachConsole` for CLI modes, selftest message loop), `logging.rs`, `i18n.rs`, `config.rs` (temp_dir, drop 0o600, Windows path detection `C:\`, `\\`, `file:///C:/`, AAC 256→192 migration), `recorder.rs`, `twitch/chat.rs`, `obs_import.rs` (Windows+mac source ids, `%APPDATA%\obs-studio`, `is_running("obs64.exe")`). UI: `ui/mod.rs` `cmd-`→`ctrl-` (+`ctrl-y`, quit `alt-f4`/`ctrl-q`), app menu moved into TitleBar dropdown, remove traffic lights; ⌘/⇧/⌥ glyphs→`Ctrl+/Shift+/Alt+`; macOS strings (System Settings, Finder, Mac, Neural Engine, Metal) → Windows equivalents in `settings.rs`, `dialogs.rs`, `gpu.rs`, `main_view.rs`, `live_panel.rs`; Menlo→Cascadia Mono; Helium via `find_app`. `build.rs`: drop `-sectcreate`. Tests needing later phases: `#[ignore = "port: Pn"]`, tracked in `PORTING.md`.
*Check*: window/layout identical, settings/scenes/dialogs, OAuth + chat, OBS import.

**P1 — D3D11, frames, capture, preview.** `platform::gpu`, `cv`, `capture` (WGC, WASAPI, MF cameras, permissions), `gfx` + `shaders.hlsl`; port `MetalResources::prepare/draw/encode_layers/commit_frame/complete_render/preview_buffer/render_preview_from_output` in `compositor.rs`; vendor patch + `main_view.rs:~2480`; `core.rs` Activity/QoS.
*Check*: all live sources at 60 fps in preview, VU meters, both canvases, move/crop, transitions; no steady-state readbacks.

**P2 — raster content.** `platform::draw`; port `compositor.rs` ~1653–2210 (images, text, cards with y-flip, countdown fonts, chat cards+emotes), `chat_feed.rs`, `twitch_alerts.rs`, box-downscale pass. Golden PNG tests regenerated on Windows (WARP).
*Check*: image, text, countdown (4 designs), chat message + feed animations, Twitch alerts vs macOS captures.

**P3 — encoders, RTMP, recording.** `platform::mf::CompressionSession` + `AacEncoder`; `engine/nal.rs` + unit tests (reference bytes); `video_encoder.rs` via `EncoderSpec` (KeyframeClock/recovery/tracks unchanged; `SESSION_LOST`/`ENCODER_MALFUNCTION` mapped); `audio.rs`; `gpu.rs` `Renderer::D3D11`, PDH, power; `config.rs` encoder labels.
*Check*: simultaneous Twitch+YouTube with vertical canvas, MP4/FLV recording validated with ffprobe, NVENC/QSV/AMF/software, live bitrate change, device-lost recovery.

**P4 — browser, segmentation, media, mouse, OBS, Enhanced.** `platform::web` + `browser.rs` (no dispatch/MainThreadMarker, audio to mixer); `platform::segment` + `segment.rs`; `mf::av` + `media.rs`; `input` hook; OBS Windows fixtures; `enhanced.rs` DXGI report + tests.
*Check*: animated transparent browser source with audio, background removal 30/60 fps, MP4/MOV with audio, extra mouse buttons while other app focused, real OBS import, Enhanced Broadcasting on NVIDIA.

**P5 — packaging & docs.** `make-icon.py` → `.ico`; `resources/windows/midulive.rc` + manifest (PerMonitorV2, longPath, UTF-8) via `embed-resource` (verify no clash with gpui manifest); portable zip (exe + onnxruntime/DirectML DLLs, models, fonts) + Inno Setup installer checking WebView2 runtime; `scripts/*.sh` → `.ps1`; `release.yml` → `windows-latest`, `Midulive-$VERSION-windows-x64.zip` + `.sha256`, tests with `MIDULIVE_WARP=1`; `about.toml` target `x86_64-pc-windows-msvc`; README, `docs/DEVELOPMENT.md`, `docs/GUIDE.md`, `SECURITY.md`, `web/index.html`, `web/main.js` (download match `-windows-x64.zip`). Remove Info.plist, entitlements, `*.lproj`, `.icns`.

## Performance parity
Zero-copy GPU pipeline: capture → 1 GPU copy into pool → compositor SRVs → NV12 program → MFT via `IMFDXGIBuffer` → preview via shared keyed-mutex texture. Readbacks only in tests / `is_black` (GPU-downscaled 48×27) / segmentation input. MMCSS + EcoQoS off on compositor/audio threads. Device-lost → rebuild renderer/pools (existing retry loop), encoders → existing recovery.

## Known limitations to document
Process-loopback & borderless capture need Win11 (build 20348+); minimized windows/DRM/UAC capture black (last frame kept); ProRes unsupported, HEVC/AV1 decode need Store extensions; Twitch Enhanced Broadcasting NVIDIA-only on Windows; hybrid laptops use adapter 0 (preview CPU fallback if sharing fails); DirectWrite metrics differ slightly from CoreText (goldens recalibrated).

## Verification (every phase)
`cargo build --release`, `cargo test` (WARP for GPU tests; hardware-encoder tests skip without MFT), `cargo run -- --selftest`, `cargo clippy`, then the manual check listed per phase. Commit on `main` after each phase passes.

---

## Estado (2026-12-09)

Hecho y verificado en Windows 11 (RTX 4050, Ryzen 7 7435HS):

- **Compila y arranca** con la UI completa: barra de título nativa con menú «Midulive», atajos `Ctrl`, textos y fuentes de Windows.
- **266 tests** pasan (`cargo test --workspace`); 9 ignorados como en macOS.
- **Composición Direct3D 11**: shaders Metal → HLSL línea a línea, NV12 por planos, reducción por bloques, transiciones.
- **Texto e imágenes**: Direct2D + DirectWrite + WIC (tarjetas, cuenta atrás, chat con logos y emojis, alertas).
- **Captura**: pantallas y ventanas (Windows.Graphics.Capture), micrófonos y audio del sistema sin el propio proceso (WASAPI process loopback), cámaras (Media Foundation).
- **Codificación**: H.264/HEVC por hardware (MFT asíncrono NVENC/QSV/AMF, entrada D3D11 sin copias, escalado en GPU para multipista) y AAC; MP4 grabado validado con ffprobe/ffmpeg.
- **Fuente de navegador**: WebView2 con controlador de composición capturado con WGC (alfa real, animaciones).
- Ratón global (`WH_MOUSE_LL`), energía (`PowerSetRequest`, EcoQoS desactivado), uso de GPU (PDH), Enhanced Broadcasting con datos reales de DXGI.
- Empaquetado: icono `.ico` y versión incrustados, `scripts/package.ps1` / `release.ps1`, workflow en `windows-latest`, docs y web.

Pendiente:

- **Quitar el fondo** (segmentación): `vision.rs` es un stub; falta ONNX Runtime + DirectML con un modelo (MediaPipe Selfie / RVM).
- **Preview sin copias**: ahora el frame del preview se lee a CPU y se pinta como imagen; falta el parche de `gpui-pre-windows` con texturas compartidas (`paint_surface`).
- **Audio de las fuentes de navegador**: suena en la salida pero queda fuera del «audio del sistema» (se excluye el árbol de procesos de Midulive); falta llevarlo al mezclador.
- Cámara y vídeos de archivo pasan por memoria (lector síncrono + subida a GPU); los vídeos girados no se giran.
- Fuente redondeada: se usa Nunito si está instalada; si no, Bahnschrift (falta incluirla).
- Identificador de pantalla = `\\.\DISPLAYn` (puede cambiar al reconectar monitores).
- La compilación `--release` (LTO + shaders de GPUI con `fxc`) no se ha probado por falta de espacio en disco.
- Las pruebas de codificador por hardware pueden fallar en paralelo con muchas sesiones NVENC a la vez; solas pasan.
