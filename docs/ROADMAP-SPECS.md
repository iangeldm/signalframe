# Roadmap de specs

Lista de specs del proyecto: los ya implementados y los `/spec` que quedan por lanzar, sacados de [ROADMAP.md](ROADMAP.md).

## Cómo usarlo

1. Copia el comando `/spec …` de la entrada que toque.
2. Responde a las preguntas. El spec se guarda en `specs/NN-slug.md` como `Borrador`.
3. Reléelo y cambia tú el estado a `Aprobado`.
4. Lanza `/spec-impl NN-slug`. Crea la rama `spec-NN-slug` y avanza paso a paso.
5. Verifica los criterios, marca el spec como `Implementado`, haz merge y marca las casillas en este documento y en `ROADMAP.md`.

`/spec` numera solo (el siguiente libre es el 34). Los códigos `R01`, `R02`… de abajo identifican entradas de este roadmap, no el número del spec.

## Reglas comunes a todos los specs

`/spec` debe respetarlas sin volver a preguntarlas:

- Escrito en español. Estados: `Borrador`, `En revisión`, `Aprobado`, `Implementado`, `Obsoleto`.
- Solo Windows. Rust, GPUI, Direct3D 11 y Media Foundation. Sin ffmpeg ni Electron.
- Todo el `unsafe` va en `crates/platform`; `src/` mantiene `#![forbid(unsafe_code)]`.
- Lo que no se usa no consume: nada gasta CPU, GPU ni hilos si está desactivado.
- Los textos visibles van en español e inglés con `tr` / `trf!`.
- Los perfiles existentes se siguen cargando: campos nuevos con `#[serde(default)]`.
- La interfaz sigue [DESIGN.md](../DESIGN.md).
- Verificación mínima: `cargo test`, `cargo clippy` sin avisos, `--selftest` y la prueba manual del spec.
- Commits con Conventional Commits y sin líneas de coautoría.

## Implementados

| Spec | Título |
| --- | --- |
| [01](../specs/01-port-base-windows.md) | Port base a Windows |
| [02](../specs/02-fuente-navegador.md) | Fuente de navegador con audio |
| [03](../specs/03-pantallas-e-importacion-obs.md) | IDs de pantalla e importación de OBS |
| [04](../specs/04-quitar-fondo.md) | Quitar el fondo de la cámara |
| [05](../specs/05-rendimiento-gpu.md) | Preview sin copias y decodificación en GPU |
| [06](../specs/06-robustez-y-release.md) | Recuperación ante fallos y release |
| [07](../specs/07-integrar-upstream.md) | Integrar Midulive 0.1.0 a 0.4.0 |
| [08](../specs/08-marca-signalframe.md) | Nombre y marca SignalFrame |
| [09](../specs/09-estabilidad-y-secretos.md) | Estabilidad y claves cifradas |
| [10](../specs/10-refactor-estructura.md) | Refactor de estructura |
| [11](../specs/11-ci-y-distribucion.md) | CI y versión 0.6.0 |
| [12](../specs/12-rediseno-interfaz.md) | Rediseño de la interfaz |
| [13](../specs/13-integrar-midulive-0.5.md) | Integrar Midulive 0.5.0 |
| [14](../specs/14-directo-y-juego.md) | Audio, atajos y herramientas para jugar en directo |
| [15](../specs/15-medicion-de-consumo.md) | Medición de consumo |
| [16](../specs/16-nombre-en-la-barra-de-tareas.md) | Nombre en la barra de tareas |
| [17](../specs/17-dispositivo-de-video.md) | «Dispositivo de vídeo» en vez de «Cámara» |
| [18](../specs/18-chat-a-izquierda-o-derecha.md) | Chat a la izquierda o a la derecha |
| [19](../specs/19-duracion-de-la-repeticion.md) | Duración libre de la repetición |
| [20](../specs/20-ver-en-vertical.md) | Ver en vertical sin activarlo |
| [21](../specs/21-dos-pausas.md) | Pausa del directo y pausa de la grabación |
| [22](../specs/22-escucharse-con-filtros.md) | Escucharte con los filtros |
| [23](../specs/23-soundboard.md) | Soundboard con atajos |
| [24](../specs/24-kick-y-filtros-del-chat.md) | Chat de Kick y filtros del chat |
| [25](../specs/25-espectadores-visibles.md) | Espectadores en la barra superior y en el chat |
| [26](../specs/26-chat-en-ventana-aparte.md) | Chat en ventana aparte y acciones por mensaje |
| [27](../specs/27-destacar-un-mensaje.md) | Destacar un mensaje sólo desde su icono, con estilo y tiempo propios |
| [28](../specs/28-paquete-para-otro-pc.md) | Exportar e importar todo en un archivo para otro PC |
| [29](../specs/29-menos-consumo.md) | Menos CPU con la ventana minimizada, micrófonos por avisos de Windows y vúmetros en silencio |
| [30](../specs/30-ventana-principal.md) | Jerarquía de Controles, avisos que llevan a la solución y paneles legibles |
| [31](../specs/31-filtros-claros.md) | Filtros de audio con lista, explicaciones, nivel en vivo y preajustes a la vista |
| [32](../specs/32-ajustes-por-tarea.md) | Ajustes por tarea y con buscador |
| [33](../specs/33-cambiar-contenido-de-una-fuente.md) | Cambiar lo que muestra una fuente desde sus propiedades |

El punto del fork es el commit `36a3769`. Lo anterior es de Midulive y no tiene spec. Los documentos originales del port se pueden leer con `git show 80b2cd5^:docs/ROADMAP-WINDOWS.md`.

## Por implementar

Están en orden recomendado. Dentro de cada fase, respeta las dependencias.

### Fase 0 — Base

- [x] **R01 · Etiquetas de codificador correctas** (sin dependencias)

  ```
  /spec Mostrar en el selector de codificador el nombre real de Windows (NVENC, Quick Sync, AMF o software) en lugar de «Apple VT»
  ```
  - Archivos: `src/config.rs` (`EncoderKind::label`), `src/ui/settings.rs`, `crates/platform/src/mf_gpu.rs` y `mf_encoder.rs`.
  - Cerrar: de dónde sale el nombre si hay varias GPU.
  - Hecho cuando: el selector muestra el codificador que de verdad se usa.

- [x] **R02 · Medición reproducible de consumo** (sin dependencias)

  ```
  /spec Crear scripts/bench.ps1 que mida CPU, memoria, GPU e hilos de todo el árbol de procesos con una escena fija y compare con una línea base
  ```
  - Base: `src/selftest.rs`; la escena de referencia está en el README (pantalla 1080p, cámara 1080p30, micro y overlay web).
  - Cerrar: duración, calentamiento, formato del informe y umbral de regresión.
  - Hecho cuando: dos ejecuciones seguidas difieren poco y hay una línea base guardada.

- [ ] **R03 · Versionado de la configuración** (sin dependencias)

  ```
  /spec Versionar el formato de config.json con migraciones y copia de seguridad automática antes de migrar
  ```
  - Archivos: `src/config.rs`, `src/config/tests.rs`.
  - Cerrar: número de copias que se guardan y cómo restaurar desde la interfaz.
  - Hecho cuando: un perfil de la 0.6.0 carga sin pérdidas y queda copia previa. Lo necesitan los paquetes de escenas.

### Fase 1 — Atajos y audio

- [x] **R04 · Atajos globales y push-to-talk** (R03)

  ```
  /spec Atajos globales de teclado configurables para cualquier acción, con push-to-talk y push-to-mute
  ```
  - Archivos: `crates/platform/src/input.rs` (hoy solo ratón), `MouseAction` en `config.rs`, `src/ui/settings.rs`.
  - Cerrar: `RegisterHotKey` o gancho de bajo nivel (push-to-talk necesita saber cuándo se suelta); conflictos; juegos como administrador; unificar con los botones del ratón.
  - Hecho cuando: con un juego en primer plano se cambia de escena y el micro solo suena con la tecla pulsada.

- [x] **R05 · Varias entradas de audio y audio por aplicación** (R03)

  ```
  /spec Mezclador con varias entradas de audio con nombre, incluidas entradas por aplicación y varios micrófonos
  ```
  - Archivos: `src/engine/audio.rs`, `devices.rs`, `AudioSettings`, `crates/platform/src/capture_win.rs` (`process_tree_audio` ya existe).
  - Cerrar: entradas globales o por escena; qué pasa si la aplicación se cierra; no duplicar el sonido con el audio del sistema; migración de micro y sistema actuales.
  - Hecho cuando: juego y Discord tienen volumen separado en la grabación.

- [x] **R06 · Cadena de filtros de audio** (R05)

  ```
  /spec Cadena de filtros de audio por entrada, ordenable y activable, con ganancia, compresor, limitador, puerta, expansor y ecualizador
  ```
  - Archivos: `src/engine/voice.rs` (compresor y filtro de graves actuales), `audio.rs`.
  - Cerrar: estructura común de filtro; parámetros y valores por defecto; presets propios; sin reservas de memoria en el hilo de audio.
  - Hecho cuando: se añaden, reordenan y desactivan filtros en directo sin chasquidos.

- [ ] **R07 · Supresión de ruido y de eco** (R06)

  La supresión de ruido y el de-esser están hechos (SPEC 14). Falta el eco.

  ```
  /spec Filtros de supresión de ruido (ligero y con modelo de IA), de-esser y reducción de eco para el micrófono
  ```
  - Cerrar: biblioteca o modelo y su licencia compatible con GPL-3.0; latencia máxima; CPU máxima.
  - Hecho cuando: un ventilador desaparece de la grabación y la CPU queda dentro del límite fijado.

- [ ] **R08 · Monitoreo y sincronía** (R05)

  Escucharse al ajustar los filtros está hecho (SPEC 22).

  ```
  /spec Monitoreo de audio en auriculares con salida elegible, modo por entrada y retardo de sincronía ajustable
  ```
  - Incluye asistente de sincronía con una palmada, balance, paso a mono e inversión de fase.
  - Cerrar: latencia objetivo y cómo evitar que el monitoreo entre en el audio del sistema.
  - Hecho cuando: la voz se oye en los auriculares y queda alineada con la cámara.

- [ ] **R09 · Pistas, mezcla por escena y ducking** (R06)

  El ducking está hecho (SPEC 14).

  ```
  /spec Enrutar cada entrada a pistas de directo, grabación y clip, con mezcla distinta por escena y ducking de la música
  ```
  - Cerrar: número de pistas; relación con la grabación multipista (R17) y el multitrack de Twitch.
  - Hecho cuando: la música suena en el directo pero no en la pista elegida.

- [ ] **R10 · Asistente y avisos de micrófono** (R06, R04)

  El soundboard (SPEC 23) y los preajustes están hechos.

  ```
  /spec Asistente de micrófono con presets, prueba de voz, medidor LUFS, avisos de saturación o silencio y soundboard
  ```
  - Cerrar: objetivo de LUFS por plataforma; formatos del soundboard. Si es demasiado grande, separar el soundboard.
  - Hecho cuando: el asistente deja un micro sin ajustar dentro del objetivo de sonoridad.

- [ ] **R11 · Plugins VST3** (R06)

  ```
  /spec Cargar plugins VST3 como filtros de audio en un proceso aislado
  ```
  - Cerrar: aislamiento ante cierres del plugin; interfaz del plugin; licencia del SDK.
  - Hecho cuando: un plugin que falla no cierra la emisión.

### Fase 2 — Compartir y migrar

- [ ] **R12 · Perfiles y colecciones de escenas** (R03)

  ```
  /spec Perfiles de ajustes y colecciones de escenas que se crean, duplican y cambian desde la app
  ```
  - Cerrar: qué es de perfil y qué de colección; dónde viven las cuentas; cambiar en directo o no.
  - Hecho cuando: se alterna entre dos montajes completos sin reiniciar.

- [ ] **R13 · Exportar e importar paquetes de escenas** (R12)

  Hecho en la SPEC 28: exportar e importar todo. Falta elegir qué incluir y las tipografías.

  ```
  /spec Exportar e importar paquetes .sfpack (ZIP) con escenas, archivos, tipografías, filtros y ajustes, sin claves ni tokens
  ```
  - Contenido y reglas: sección «Paquetes de escenas» de `ROADMAP.md`.
  - Cerrar: manifiesto y versión; rutas relativas; URL de alertas con token; tipografías no redistribuibles; asociación de la extensión.
  - Seguridad obligatoria: rechazar rutas que salgan de la carpeta, limitar el tamaño descomprimido y pedir confirmación para HTML y URL.
  - Hecho cuando: un montaje exportado se ve igual en otro PC tras elegir cámara y micro, y el ZIP no contiene secretos.

- [ ] **R14 · Asistente de importación de OBS** (R12)

  Importar desde Ajustes está hecho (SPEC 14).

  ```
  /spec Asistente en la interfaz para importar perfil y escenas de OBS, con informe y reimportación de cambios
  ```
  - Archivos: `src/obs_import.rs` (ya funciona por línea de órdenes).
  - Cerrar: cómo se identifica una fuente ya importada; qué pasa si se editó en los dos sitios.
  - Hecho cuando: se importa sin consola y una reimportación no duplica ni pisa cambios locales.

- [ ] **R15 · Fuentes de OBS que hoy se omiten** (R14, R05, R06, R24)

  ```
  /spec Importar de OBS grupos, escenas anidadas, listas VLC, audio de aplicación y filtros
  ```
  - Cerrar: tabla de equivalencias filtro a filtro.
  - Hecho cuando: el informe no lista esos elementos.

- [ ] **R16 · Importar desde Streamlabs Desktop** (R13, R14)

  ```
  /spec Importar colecciones locales y archivos .overlay de Streamlabs Desktop
  ```
  - Primer paso del plan: estudiar el formato con archivos reales y anotar qué se puede traer.
  - Hecho cuando: un `.overlay` de ejemplo se ve reconocible y con informe de lo omitido.

### Fase 3 — Grabación y vídeo

- [ ] **R17 · Grabación avanzada** (R09)

  La pausa está hecha (SPEC 21).

  ```
  /spec Grabación multipista, pausa, división por tiempo o tamaño, plantilla de nombre y lienzo vertical
  ```
  - Archivos: `src/engine/recorder.rs`.
  - Hecho cuando: ffprobe muestra las pistas y los trozos se reproducen.

- [ ] **R18 · Replay buffer, clips y marcadores** (R04)

  La repetición (SPEC 14 y 19) y los marcadores de Twitch están hechos. Faltan las capturas.

  ```
  /spec Replay buffer en memoria con los últimos N segundos, marcadores de directo y capturas, con atajos
  ```
  - Reutilizar el vídeo ya codificado; no abrir un segundo codificador.
  - Cerrar: límite de memoria, duración y comportamiento sin directo ni grabación.
  - Hecho cuando: un atajo guarda un MP4 de los últimos 30 s.

- [ ] **R19 · Opciones avanzadas de vídeo y codificador** (R01)

  ```
  /spec Resolución de salida y fps libres, filtro de escalado, preset del codificador, B-frames, look-ahead, CQP y VBR, y elección de GPU
  ```
  - Cerrar: qué admite cada fabricante; lo no soportado se oculta.
  - Hecho cuando: cada ajuste se refleja en el archivo según ffprobe.

- [ ] **R20 · AV1, color y HDR** (R19)

  ```
  /spec Codificación AV1 por hardware, espacio y rango de color y conversión de HDR a SDR
  ```
  - Cerrar: qué plataformas aceptan AV1; equipos sin codificador.
  - Hecho cuando: los colores de una carta de prueba coinciden y AV1 graba donde hay hardware.

- [ ] **R21 · Salidas por destino y protocolos nuevos** (R19)

  ```
  /spec Bitrate y resolución por destino, retardo de emisión, prueba de red y salida SRT y WHIP
  ```
  - Archivos: `src/engine/output.rs`, `rtmp.rs`. Probablemente dos specs: ajustes por destino y protocolos.
  - Hecho cuando: dos destinos reciben calidades distintas y SRT llega a un servidor local.

### Fase 4 — Fuentes, filtros y escenas

- [ ] **R22 · Opciones de cámara** (R03)

  ```
  /spec Elegir resolución, fps y formato de la cámara, controlar exposición, blancos, enfoque y zoom, y espejar o voltear
  ```
  - Archivos: `crates/platform/src/capture_win.rs`, `src/ui/dialogs.rs`. Incluye la lectura asíncrona pendiente.
  - Hecho cuando: los cambios se ven en vivo y se conservan.

- [ ] **R23 · Texto y opciones de fuentes actuales** (R03)

  ```
  /spec Ampliar las opciones de texto, imagen, vídeo, pantalla, navegador, color y chat
  ```
  - Lista exacta: «Más opciones en las fuentes actuales» de `ROADMAP.md`. Incluir Nunito en el ejecutable.
  - Conviene dividir en texto, multimedia y chat.
  - Hecho cuando: cada opción se ve en el preview y en el directo.

- [ ] **R24 · Grupos y escenas anidadas** (R03)

  ```
  /spec Agrupar fuentes y usar una escena como fuente dentro de otra
  ```
  - Archivos: `Scene` y `Source` en `config.rs`, `compositor.rs`, `ui/main_view/dock.rs`.
  - Cerrar: ciclos, lienzo vertical y deshacer.
  - Hecho cuando: un grupo se mueve como una pieza.

- [ ] **R25 · Fuentes nuevas simples** (R23)

  ```
  /spec Fuentes de reloj, cronómetro, tiempo en directo, texto desde archivo, formas y código QR
  ```
  - Hecho cuando: cada una se añade desde «+» y no redibuja si no cambia.

- [ ] **R26 · Fuentes nuevas de medios y datos** (R23, R05)

  ```
  /spec Fuentes de carrusel de imágenes, lista de reproducción, medio remoto, «sonando ahora», metas y contadores, y captura de juego
  ```
  - Primer paso: decidir si la captura de juego aporta algo frente a la de ventana.
  - Conviene dividir en varios specs.

- [ ] **R27 · Transformación y alineación** (R03)

  ```
  /spec Rotación, voltear, posición y tamaño numéricos, alinear y distribuir, guías, cuadrícula y zonas seguras
  ```
  - Hecho cuando: funciona en los dos lienzos y con deshacer.

- [ ] **R28 · Filtros visuales** (R27)

  ```
  /spec Cadena de filtros visuales en GPU: chroma key, color, LUT, desenfoque, pixelado, nitidez, fusión y máscara por imagen
  ```
  - Archivos: `src/engine/compositor.rs`, `compositor/shaders.hlsl`. Misma idea de cadena que en audio (R06); incluye copiar y pegar filtros.
  - Hecho cuando: un filtro apagado no añade pasadas de GPU.

- [ ] **R29 · Fondo y encuadre de cámara** (R28)

  ```
  /spec Desenfocar o sustituir el fondo de la cámara y encuadre automático que sigue la cara
  ```
  - Base: `engine/segment.rs`.
  - Hecho cuando: cumple el límite de CPU fijado en el spec.

- [ ] **R30 · Modo estudio y transiciones** (R04)

  ```
  /spec Modo estudio, transiciones de deslizar, zoom y stinger, transición por escena y animaciones de entrada y salida por fuente
  ```
  - Hecho cuando: se prepara una escena sin que salga al aire.

- [ ] **R31 · Automatizaciones y plantillas** (R30, R12)

  Las plantillas y el cambio de escena por ventana están hechos (SPEC 14).

  ```
  /spec Automatizaciones por eventos, cambio de escena según la ventana activa, multivista y escenas de plantilla
  ```
  - Cerrar: lista cerrada de disparadores y acciones; cómo evitar bucles.

### Fase 5 — Interacción y plataformas

- [ ] **R32 · API de control y Stream Deck** (R04)

  ```
  /spec API WebSocket local para controlar la app, con compatibilidad obs-websocket si es viable
  ```
  - Seguridad obligatoria: apagada por defecto, solo local, con contraseña.
  - Hecho cuando: un Stream Deck cambia de escena.

- [ ] **R33 · Mando móvil y MIDI** (R32)

  ```
  /spec Mando desde el móvil en la red local y controles MIDI
  ```

- [ ] **R34 · Cámara virtual, proyector y ventanas acoplables** (sin dependencias)

  ```
  /spec Cámara virtual para Discord y Zoom, proyector a pantalla completa y paneles separables
  ```
  - Cámara virtual: `MFCreateVirtualCamera` solo existe en Windows 11; decidir qué pasa en Windows 10. Conviene spec propio.

- [ ] **R35 · Chat y eventos** (sin dependencias)

  El chat de Kick (SPEC 24) y la moderación rápida de Twitch (SPEC 26) están hechos.

  ```
  /spec Chat de Kick y TikTok donde se permita, panel de eventos, moderación rápida y lectura por voz
  ```
  - Primer paso: comprobar qué API oficial ofrece cada plataforma.

- [ ] **R36 · Alertas propias y funciones de Twitch** (R35)

  ```
  /spec Alertas editables propias, puntos de canal, encuestas, predicciones, clips y título común para todas las plataformas
  ```
  - Conviene dividir en alertas y funciones de plataforma.

### Fase 6 — General, rendimiento y deuda

- [ ] **R37 · Primer arranque y diagnóstico** (R14)

  ```
  /spec Asistente de primer arranque, resumen al terminar el directo, diagnóstico exportable sin datos privados y modo privacidad
  ```

- [ ] **R38 · Preferencias de la aplicación** (R03)

  ```
  /spec Temas, tamaño de interfaz, disposición de paneles, inicio con Windows, bandeja, confirmación al cerrar, más idiomas y accesibilidad
  ```
  - Idiomas y accesibilidad merecen spec propio: `tr` hoy solo admite dos idiomas.

- [ ] **R39 · Consumo del overlay web y del proceso principal** (R02)

  ```
  /spec Reducir la CPU del overlay de WebView2 y del proceso principal hasta igualar o mejorar a OBS
  ```
  - Perfilar con ETW/WPR antes de cambiar nada. Revisar también los hilos.
  - Hecho cuando: `bench.ps1` muestra CPU menor o igual que OBS.

- [ ] **R40 · Consumo del recorte de fondo y modo juego** (R02)

  El modo juego está hecho (SPEC 14).

  ```
  /spec Bajar la CPU de quitar el fondo y añadir un modo de bajo consumo para jugar
  ```
  - Ideas: segmentar un frame de cada dos, entrada en GPU sin pasar por CPU, fp16.
  - Hecho cuando: el recorte añade menos de 5 puntos a 1080p30.

- [ ] **R41 · Flecos del port y robustez** (sin dependencias)

  ```
  /spec Cerrar pendientes del port: borde de captura en Windows 10, estado térmico, dispositivos por notificaciones y pruebas de larga duración, TDR real y cambio de salida de audio
  ```
  - Lista: «Pendiente del port a Windows» de `ROADMAP.md`.

- [ ] **R42 · Firma e instalador** (sin dependencias)

  ```
  /spec Firmar el ejecutable y crear un instalador que compruebe WebView2
  ```
  - Necesita un certificado.

- [ ] **R43 · Limpieza de estructura** (cuando se toque cada zona)

  ```
  /spec Partir compositor.rs, config.rs, main_view.rs y dialogs.rs y limpiar los restos de macOS
  ```
  - Sin cambios de comportamiento. Intentar subir los parches de `vendor/` al proyecto original.
  - Mejor hacerlo por partes, justo antes del spec que toque cada archivo.
