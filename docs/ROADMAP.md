# Roadmap

Objetivo: una app de directo optimizada, bien estructurada, que consuma muy poco y que cubra lo que necesita cualquier persona que hace streaming.

Quedan fuera de esta lista las licencias, la publicación y lo relacionado.

## Orden propuesto

1. Medir la CPU de nuevo.
2. Atajos globales.
3. Audio: supresión de ruido, audio por aplicación, monitoreo y retardo de sincronía.
4. Replay buffer.
5. El resto.

Los archivos grandes se parten cuando se toque su zona, no todos a la vez.

## Funciones

### Básicas (las usa casi todo el mundo)

- [ ] Atajos globales de teclado y push-to-talk. Hoy solo los botones extra del ratón funcionan con la app en segundo plano.
- [ ] Supresión de ruido y puerta de ruido. Hoy hay filtro de graves y compresor.
- [ ] Audio por aplicación (juego, Discord, música por separado). La captura por proceso ya existe en `crates/platform/src/capture_win.rs`; falta exponerla como fuente.
- [ ] Monitoreo de audio en auriculares.
- [ ] Varios micrófonos o entradas de audio.
- [ ] Retardo de sincronía por fuente (cámara frente a micrófono).
- [ ] Replay buffer (guardar los últimos N segundos).

### Segundo nivel

- [ ] Cámara virtual (Discord, Zoom).
- [ ] Chroma key.
- [ ] Voltear y espejar la cámara.
- [ ] Grabación multipista.
- [ ] Stream Deck o API WebSocket.
- [ ] Perfiles y colecciones de escenas.
- [ ] Chat de Kick (hoy solo Twitch y YouTube).
- [ ] Clips y marcadores.
- [ ] Modo estudio.
- [ ] Codificación AV1.

## Rendimiento

- [ ] Volver a medir frente a OBS. La tabla del README da 46 % de un núcleo frente a 32 % de OBS, con cerca de la mitad en el overlay de WebView2.
- [ ] Bajar el coste del overlay de WebView2.
- [ ] Perfilar el proceso principal con ETW/WPR (captura, compositor, codificador y audio).
- [ ] Script de medición reproducible (`scripts/bench.ps1`) para detectar regresiones.
- [ ] Revisar el número de hilos (206 en la última medición publicada).
- [ ] Quitar el fondo: el objetivo era subir menos de 5 puntos de CPU y sube unos 10. Ideas: segmentar un frame de cada dos a 60 fps, entrada en GPU sin pasar por CPU, modelo fp16.

## Estructura

- [ ] Partir los archivos grandes: `engine/compositor.rs`, `config.rs`, `ui/main_view.rs`, `ui/dialogs.rs`.
- [ ] Limpiar los restos de macOS en comentarios y nombres (numeración de botones del ratón, «Accesibilidad», `replayd`).
- [ ] Intentar subir al proyecto original los parches de GPUI de `vendor/`.

## Pendiente del port a Windows

El port funciona. Esto es lo que quedó sin hacer:

- [ ] Incluir la fuente redondeada (Nunito). Hoy solo se usa si está instalada.
- [ ] Ocultar el borde de captura en Windows 10 (`GraphicsCaptureAccess::RequestAccessAsync`). Hace falta un Windows 10 para probarlo.
- [ ] Estado térmico real. Hoy siempre es `Nominal`.
- [ ] Lectura asíncrona de la cámara (`IMFSourceReaderCallback`).
- [ ] Detectar cámaras y micrófonos al conectarlos por notificaciones, no por sondeo.
- [ ] Prueba de larga duración emitiendo a un servidor RTMP local.
- [ ] Probar en vivo la recuperación ante un TDR real y el cambio de salida de audio predeterminada.
- [ ] Firmar el ejecutable. El script ya lo admite; falta el certificado.
- [ ] Instalador (opcional).
