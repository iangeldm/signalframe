# SignalFrame 0.7.0: plan por tandas

> **Terminado:** publicado como [v0.7.0](https://github.com/iangelmanuel/signalframe/releases/tag/v0.7.0) el 2026-12-23. Se conserva como registro; lo pendiente está en [ROADMAP.md](ROADMAP.md).

## Context

Lista de 16 peticiones para que SignalFrame sea el administrador general de tus directos. Se implementan en 6 tandas, con un commit y un spec ya implementado por función, en `main`. Al terminar todo: versión 0.7.0, instalación en tu PC y un único push.

Decisiones tuyas:
- Kick por vía no oficial, sólo lectura. TikTok y las demás quedan fuera.
- Exportación con claves sólo si pones contraseña.
- Parada tras cada tanda para que pruebes.
- Push sólo al final, cuando compile y esté instalado en tu PC.

Ya existe y se amplía, no se rehace: chat Twitch + YouTube, espectadores en la barra de estado, fuente «Chat individual», repetición (15 a 600 s), copia `.json` de la configuración y filtros de audio.

**Impeccable ya está instalado** (4.13.16, global) y sus hooks ya están en `~/.claude/settings.json`. Su detector automático sólo analiza web, no Rust: vigilará `web/`, y para la app se usan sus guías con capturas reales.

## Reglas por función

1. Implementar con pruebas. Textos con `tr`/`trf!`, campos nuevos con `#[serde(default)]`, `unsafe` sólo en `crates/platform`, colores sólo de `palette`.
2. Verificar (ver «Verificación»).
3. Escribir `specs/NN-slug.md` con el formato de `specs/14-directo-y-juego.md` y estado `Implementado`, sin usar la skill.
4. Marcar la casilla en `PLAN.md` y, si aplica, en `docs/ROADMAP.md` y `docs/ROADMAP-SPECS.md`.
5. Un commit Conventional Commits, **sin coautoría ni mención a Claude**. Sin push.

**Primer paso:** crear `PLAN.md` en la raíz con este plan, casillas de estado y notas para retomar. Tras cada tanda puedes hacer `/clear` y decir «sigue con PLAN.md».

## Tanda 1: base y cambios rápidos

- [x] **15 · Medición de consumo.** `scripts/bench.ps1`: CPU, memoria, GPU e hilos con una escena fija, en un minuto aproximadamente. Se guarda la línea base antes de tocar nada.
- [x] **16 · Nombre en la barra de tareas.** Causa: `TitleBar::window_options()` abre la ventana con `title: None`. Poner el título «SignalFrame» en `src/ui/mod.rs` (`run`) y llamar a `cx.set_app_identity`.
- [x] **17 · «Dispositivo de vídeo».** Renombrar «Cámara» en `config.rs`, `dialogs.rs` y `dock.rs`. No cambia `SourceKind::Camera` ni los nombres de tus fuentes.
- [x] **18 · Chat a izquierda o derecha.** `UiSettings::chat_left`, orden en `Shell::render` y botón en la cabecera del panel.
- [x] **19 · Duración de la repetición libre.** Campo de 5 a 900 s además de los valores fijos, también desde un menú junto al botón. Por defecto 30 s. Avisar de la memoria estimada (tope actual de 768 MiB).
- [x] **20 · Ver en vertical.** Botón en la barra superior que muestra el lienzo vertical aunque esté apagado. Usa `Engine::set_vertical` y `ensure_vertical_layouts` sin tocar `vertical.enabled`, así que no cambia destinos ni emite nada. Al cerrarlo deja de gastar GPU.

## Tanda 2: grabación y audio

- [x] **21 · Dos pausas.** En `controls_panel` (`dock.rs`):
  - La pausa actual (escena de descanso y micro silenciado) pasa debajo de «Iniciar transmisión».
  - Su sitio lo ocupa «Pausar grabación», activo sólo al grabar.
  - Al reanudar se pide un keyframe y `Rebase` (`recorder.rs`) resta el hueco: sale **un solo MP4** continuo, sin recodificar. El directo no se entera.
  - Si la grabación comparte codificador con el directo, puede tardar en reanudar hasta el siguiente keyframe (2 s por defecto).
  - `MouseAction::ToggleRecordPause` para atajos. Contador y aviso de pausa visibles.
- [x] **22 · Escucharme con los filtros.** Botón «Escuchar» en `audio_filters.rs`.
  - Salida WASAPI nueva en `crates/platform`, alimentada en `AudioInput` justo después de los filtros. Funciona aunque el micro esté silenciado en el directo.
  - Se apaga al cerrar el diálogo. Aviso de usar auriculares.
  - **Riesgo principal:** que el audio del sistema vuelva a capturar tu voz. Hay que excluir el sonido del propio proceso de esa captura y probarlo.
- [x] **23 · Soundboard.** Lista de sonidos (mp3, wav, m4a, flac) con nombre y volumen.
  - Se decodifican con `Asset::reader` (`platform/av.rs`) y los suma `Mixer::process`, sin hilos nuevos.
  - `MouseAction::PlaySound(id)`: atajos de teclado y botones del ratón. Opciones de parar todo y de oírlo en tus auriculares, con la salida del 22.

## Tanda 3: chat y espectadores

- [x] **24 · Kick y filtros del chat.**
  - Módulo `src/kick`: el canal se escribe en Ajustes. Mensajes por su websocket público y espectadores por su web. Si falla, avisa en el panel y no afecta al resto.
  - Primero se comprueba que Kick no bloquee el acceso. Si lo bloquea, te lo digo antes de seguir.
  - `ChatPlatforms` y `Viewers` admiten Kick sin romper perfiles guardados.
  - Filtros en el panel: plataforma, moderadores y suscriptores, menciones y búsqueda. Sólo cambian lo que ves. El icono de plataforma ya se pinta en cada mensaje.
- [x] **25 · Espectadores visibles.** Total y desglose por plataforma en la barra superior y en el panel de chat. «—» si una plataforma no responde.
- [x] **26 · Chat en ventana aparte.** Botón «Sacar chat»: abre otra ventana con el mismo `Chat` y su propio desplazamiento, que hoy vive en `Chat::scroller`.
  - Ctrl + `+` y Ctrl + `=` agrandan, Ctrl + `-` reduce y Ctrl + `0` restablece. Zoom, tamaño y posición propios y guardados.
  - Opción de siempre encima. Menú por mensaje: copiar, responder, destacar y, en Twitch, borrar o expulsar temporalmente.
  - Al cerrarla vuelve al panel. Al salir de la app se cierra también.
- [x] **27 · Destacar un mensaje.** Hoy cualquier clic en la fila lo pone en directo: pasa a hacerlo **sólo el icono**, siempre visible junto al mensaje. La fuente gana estilo propio (fuente, colores, fondo, icono de plataforma) y tiempo para ocultarse sola. Conserva nombre, foto y emojis, con una inicial si no hay foto.

## Tanda 4: llevarse todo a otro PC

- [x] **28 · Paquete `.sfpack` (ZIP).** En Ajustes → General: exportar e importar.
  - Contiene ajustes, escenas, orden, atajos, filtros, imágenes, vídeos, sonidos y páginas locales. Las rutas se reescriben al importar.
  - Claves y sesiones: sólo con contraseña (Argon2id + ChaCha20-Poly1305), y al importar se vuelven a cifrar para el nuevo usuario de Windows.
  - Las URL de navegador pueden llevar tokens de alertas: el diálogo lo advierte si exportas sin contraseña.
  - Importación segura: rechaza rutas que salgan de la carpeta, limita el tamaño, pide confirmación para HTML y URL, y guarda copia de lo anterior.
  - Cámara, micro y pantalla dependen del equipo: se buscan por nombre y un informe lista lo que haya que elegir.
  - Dependencias nuevas: `zip`, `argon2`, `chacha20poly1305`. Actualizar `THIRD_PARTY_LICENSES.md`.

## Tanda 5: rendimiento

- [x] **29 · Menos consumo.** Medir con `bench.ps1`, cambiar y volver a medir. Sólo se queda lo que mejore sin cambiar comportamiento. Candidatos:
  - Dispositivos de audio: hoy se consultan cada segundo (`MainView::tick`); pasar a avisos del sistema.
  - Vúmetros a 60 Hz: bajar en segundo plano y en modo juego.
  - Hilo de audio despierto cada 21 ms aunque nadie lo use.
  - Copias de `Config` al guardar y arrastrar controles, repintados de más y memoria de imágenes del chat.
  - Overlays web (WebView2) ocultos y tiempo de arranque.
  - El spec incluye la tabla de antes y después.

## Tanda 6: diseño

Va al final para cubrir también lo nuevo. **Los colores no cambian** y se mantiene la identidad de `DESIGN.md`. Se usa Impeccable (`critique`, `layout`, `clarify`, `polish`) sobre capturas de la app, y te enseño antes y después.

- [x] **30 · Ventana principal.** Jerarquía de Controles (emitir, grabar, herramientas), barra superior, cabeceras de panel, estados vacíos que explican qué hacer y textos claros.
- [x] **31 · Filtros de audio.** Lista de filtros a la izquierda y ajustes a la derecha, medidor en vivo, preajustes visibles, explicación de cada filtro y botón «Escuchar» destacado.
- [x] **32 · Ajustes.** Secciones reagrupadas por tarea, buscador, opciones avanzadas plegadas y filas uniformes. Mismos componentes en los demás diálogos.
- Actualizar `DESIGN.md` y la captura del README.

## Cierre: versión 0.7.0

Funciones nuevas suben `MINOR` según `docs/VERSIONING.md`.

1. Commit `build: set the version to 0.7.0` y guías al día.
2. `cargo build --release` y `scripts/install.ps1` (la app debe estar cerrada). Pruebas la versión instalada.
3. Con tu visto bueno, `scripts/release.ps1 0.7.0`: sube todos los commits a `origin/main`. **Ese commit también hace que GitHub Actions cree la etiqueta `v0.7.0` y publique la release con el zip.** Nunca se toca `upstream`.
4. Comprobar la Action con `gh --repo iangelmanuel/signalframe`; sin `--repo`, `gh` apunta a Midulive.

## Verificación

- **Cada función:** `cargo clippy --all-targets` sin avisos y `cargo test` completo. Compilar una vez con `--no-run` y lanzar a la vez grupos independientes; las pruebas que usan el codificador de la GPU van en un solo grupo para no saturarla.
- **Motor (20 a 23, 29):** además `cargo run -- --selftest --secs 5`.
- **Pruebas nuevas clave:**
  - 21: MP4 con dos pausas, tiempos continuos y audio alineado.
  - 22: la voz no reaparece en la captura del sistema.
  - 24: mensajes de Kick guardados como ejemplo y perfiles antiguos que siguen cargando.
  - 28: ida y vuelta idéntica en otra carpeta (`SIGNALFRAME_CONFIG_DIR`), contraseña incorrecta, ZIP malicioso y ningún secreto sin contraseña.
- **Interfaz:** abrir la app con un perfil de prueba (`SIGNALFRAME_CONFIG_DIR`), no con el tuyo, y revisar capturas en español e inglés.
- **Fin de tanda:** resumen corto con lo que debes probar a mano (micro, auriculares, directo real) y lo que no haya podido comprobar.

## Notas para retomar

- Siguiente paso: la primera casilla sin marcar.
- Perfil de pruebas: `SIGNALFRAME_CONFIG_DIR` apuntando a una carpeta temporal.
- Línea base de consumo (0.6.0, `a54baae`): reposo 1,63 % CPU, 277 MB; grabando 2,33 % CPU, 23,4 % GPU, 331 MB. Está en `target/bench-baseline.json`.
- Si `cargo` no arranca, falta `rustup.exe` en `~/.cargo/bin`: usar `~/.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin`.

## Fallo pendiente de investigar

**Caída intermitente al dibujar tarjetas (Direct2D).** Vista 2 veces el 2026-12-23 en las pruebas, sólo con la CPU cargada; una de ellas capturada con `cdb`.

- Pila: `platform::draw::Canvas::new` → `ID2D1RenderTarget::BeginDraw` → `d3d11!FlushDeletionPool` → `DecRef<CBlendState>`: usa un objeto ya liberado, cuya memoria contenía píxeles (`cc0d0e12`).
- A la vez, dos pruebas abrían codificadores de la GPU (`mf_encoder::Encoder::new`) y otra codificaba AAC.
- Descartado: dibujar desde 8 hilos a la vez (24.000 tarjetas con foto, texto y sombra) no lo reproduce. El soundboard aún no se había ejecutado en la caída capturada.
- Para repetirlo: el grupo `engine:: ui::` bajo `cdb -g -G`, con 6 procesos ocupando la CPU; cayó en la tercera vuelta.
- Siguiente paso: revisar la vida de texturas y búferes al abrir y cerrar codificadores (`mf_encoder.rs`, `buffer.rs`).
