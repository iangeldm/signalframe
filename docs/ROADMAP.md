# Roadmap

Objetivo: una app de directo optimizada, bien estructurada, que consuma muy poco y que cubra lo que necesita cualquier persona que hace streaming.

Quedan fuera de esta lista las licencias, la publicación y lo relacionado.

Lo marcado está hecho; el detalle de cada función está en su [spec](ROADMAP-SPECS.md#implementados).

## Orden propuesto

1. Medir de nuevo el consumo frente a OBS y resolver los errores conocidos.
2. Audio: monitoreo durante todo el directo y retardo de sincronía.
3. Panel de eventos (seguidores, suscripciones, raids).
4. Más fuentes y más opciones por fuente.
5. Asistente de primer arranque y Streamlabs.
6. El resto.

Reglas para todo lo nuevo:

- Lo que no se usa no consume: cada filtro, fuente o función solo gasta recursos mientras está activa.
- Cada ajuste tiene un valor por defecto que funciona y un botón para restaurarlo. Lo avanzado va plegado.
- Los archivos grandes se parten cuando se toque su zona, no todos a la vez.

## Errores conocidos

- [x] El selector de codificador muestra «Apple VT H.264 / HEVC» (`EncoderKind::label` en `config.rs`). Ahora muestra si usa la GPU o el procesador.
- [ ] Cierre inesperado al dibujar tarjetas con Direct2D (`platform::draw::Canvas::new` → `BeginDraw`). Visto dos veces, sólo en pruebas con la CPU cargada; una tercera caída, sin pila, ocurrió también con los codificadores abiertos. Detalles y siguiente paso en [el plan de la 0.7.0](PLAN-0.7.0.md#fallo-pendiente-de-investigar).

## Audio

### Entradas y mezcla

- [x] Varios micrófonos o entradas de audio, cada uno con su nombre.
- [x] Audio por aplicación (juego, Discord, música por separado).
- [ ] Monitoreo en auriculares durante todo el directo (al ajustar los filtros ya se puede), con salida elegible y modo por pista (solo oír, solo emitir o ambos).
- [ ] Retardo de sincronía por entrada (cámara frente a micrófono), con un asistente que lo calcule con una palmada.
- [ ] Balance (paneo) por entrada. Mono e inversión de polaridad ya son filtros.
- [ ] Pistas de audio: elegir qué va al directo, a la grabación y al clip (por ejemplo, música fuera del VOD).
- [ ] Mezcla distinta por escena (volúmenes y silencios).

### Cadena de filtros

Filtros que se añaden, ordenan, activan y desactivan por entrada. 

- [x] Ganancia.
- [x] Supresión de ruido (ligera y con modelo de IA).
- [x] Puerta de ruido y expansor.
- [x] Compresor con umbral, ratio, ataque, liberación y ganancia de salida.
- [x] Limitador.
- [ ] Ecualizador paramétrico. El de 3 bandas ya está.
- [x] De-esser.
- [ ] Reducción de eco (para quien usa altavoces).
- [x] Ducking: la música baja sola cuando hablas.
- [ ] Efectos de voz (tono, reverberación).
- [ ] Plugins VST3.
- [ ] Presets de micrófono propios. Los tres de serie (voz clara, habitación ruidosa, voz de radio) ya están.

### Control y avisos

- [ ] Asistente de micrófono: graba unos segundos y propone ganancia y filtros.
- [ ] Medidor de sonoridad (LUFS) con objetivo recomendado.
- [ ] Aviso si el micro lleva tiempo en silencio. Los de saturación y «hablas silenciado» ya están.
- [ ] Grabar una prueba de voz y escucharla antes del directo.
- [x] Soundboard con atajos globales.

## Vídeo y salida

- [ ] Resolución de salida distinta de la del lienzo, con filtro de escalado elegible.
- [x] Resolución y fps personalizados.
- [ ] Preset del codificador (rendimiento o calidad), B-frames, look-ahead y ajuste psicovisual.
- [ ] Modos CQP y VBR además de CBR y ABR.
- [ ] Codificación AV1.
- [ ] Elegir la GPU en equipos con dos.
- [ ] Espacio y rango de color (709/601, parcial/completo) y HDR a SDR.
- [ ] Prueba de red y del equipo que proponga resolución, fps y bitrate.
- [ ] Retardo de emisión configurable.
- [ ] Ajustes de salida distintos por destino (bitrate y resolución).
- [ ] SRT y WHIP además de RTMP.

## Grabación

- [x] Replay buffer (guardar los últimos N segundos).
- [ ] Grabación multipista.
- [x] Pausar y reanudar.
- [ ] Plantilla para el nombre de archivo y carpetas por fecha o juego.
- [ ] Dividir por duración o tamaño.
- [ ] Grabar también el lienzo vertical.
- [ ] Capturas de pantalla del programa con un atajo.
- [ ] Archivo de tiempos con los marcadores, para editar. Los marcadores de Twitch ya están.

## Fuentes

### Fuentes nuevas

- [ ] Entrada de audio y audio de aplicación.
- [ ] Captura de juego dedicada (si la captura de ventana no basta).
- [ ] Grupo de fuentes y escena dentro de otra escena.
- [ ] Carrusel de imágenes y lista de reproducción de vídeos o música.
- [ ] Vídeo o audio remoto (URL).
- [ ] Reloj, cronómetro y contador de tiempo en directo.
- [ ] «Sonando ahora» (música en reproducción).
- [ ] Texto leído desde un archivo.
- [ ] Código QR.
- [ ] Formas (rectángulo, línea, degradado).
- [ ] Contadores y metas (seguidores, suscripciones).

### Más opciones en las fuentes actuales

- [x] Cambiar la pantalla, la ventana, el dispositivo o el archivo de una fuente desde sus propiedades.
- [ ] **Cámara:** resolución, fps y formato; exposición, balance de blancos, enfoque y zoom; espejar y voltear.
- [ ] **Texto:** familia de fuente, negrita y cursiva, contorno, sombra, fondo, degradado, alineación, interlineado y desplazamiento.
- [ ] **Imagen:** modo de ajuste (rellenar, contener, estirar).
- [ ] **Vídeo:** volumen, velocidad, inicio y fin, reiniciar al mostrarse y qué hacer al terminar.
- [ ] **Pantalla y ventana:** recortar a una zona, ocultar contraseñas o notificaciones y seguir a la ventana activa.
- [ ] **Navegador:** interactuar con la página, recargar al mostrarse y apagar cuando no se ve.
- [ ] **Color:** tamaño, degradado y opacidad.
- [ ] **Chat:** más estilos, filtros de palabras, ocultar bots y comandos, y duración de cada mensaje.

### Transformación y filtros visuales

- [ ] Rotación, voltear y valores numéricos de posición y tamaño.
- [ ] Alinear y distribuir, guías, cuadrícula y zonas seguras de cada plataforma.
- [x] Chroma key y clave de color.
- [ ] Tono, gamma y LUT. Brillo, contraste y saturación ya están.
- [ ] Desenfoque, pixelado y nitidez.
- [ ] Fondo desenfocado o sustituido en la cámara, no solo recortado.
- [ ] Encuadre automático que sigue la cara.
- [ ] Modos de fusión y máscara desde una imagen.
- [ ] Animación de entrada y salida por fuente.
- [ ] Copiar y pegar filtros entre fuentes.

## Escenas y transiciones

- [ ] Modo estudio (preparar una escena antes de mostrarla).
- [ ] Más transiciones: zoom y vídeo de transición (stinger). Deslizar ya está.
- [ ] Transición distinta por escena.
- [ ] Miniaturas de escenas en una vista múltiple.
- [x] Escenas de plantilla: «Empezamos pronto», «Ahora vuelvo», «Fin».
- [ ] Perfiles y colecciones de escenas, para cambiar de configuración completa.
- [x] Cambio automático de escena según la ventana activa.
- [ ] Automatizaciones: «al empezar el directo», «al llegar a cero la cuenta atrás», «a tal hora».

## Paquetes de escenas (exportar e importar)

Un solo archivo comprimido (`.sfpack`, un ZIP por dentro) para pasar un montaje a otro PC o compartirlo como preset.

Contenido:

- [x] Escenas, fuentes, posiciones, filtros, efectos y transiciones.
- [x] Imágenes, vídeos, sonidos y HTML local usados por las fuentes.
- [ ] Tipografías.
- [x] Ajustes de vídeo, audio, salida, atajos y estilos de chat.
- [ ] Manifiesto con versión, autor, descripción y vista previa.

Exportar:

- [ ] Elegir qué escenas y qué ajustes incluir.
- [x] Reunir los archivos y usar rutas relativas dentro del paquete.
- [x] Claves de emisión y sesiones, sólo cifradas con una contraseña.
- [x] Avisar de las URL de navegador que puedan llevar un token (alertas).
- [ ] Avisar de tipografías que no se deban redistribuir.

Importar:

- [ ] Arrastrar el archivo a la ventana o abrirlo con doble clic.
- [x] Vista previa del contenido antes de aplicar nada.
- [ ] Asistente para elegir la cámara, el micrófono y la pantalla de este equipo.
- [ ] Ajustar el montaje si la resolución es distinta.
- [x] Sustituir lo que hay, con copia de seguridad previa.
- [ ] Añadir como colección nueva.
- [x] Tratar el paquete como no confiable: validar rutas y tamaños al descomprimir y pedir confirmación para páginas web y archivos HTML.

## Importar desde OBS y Streamlabs

OBS ya se puede importar desde Ajustes → General y por línea de órdenes (`--import-obs`, con `--dry-run`).

- [ ] Asistente en el primer arranque. Importar desde Ajustes → General ya se puede.
- [ ] Elegir perfil y colección, y añadir sin sustituir lo que ya hay.
- [ ] Traer lo que hoy se omite: grupos, escenas anidadas, listas VLC, captura de audio de aplicación y la mayoría de los filtros.
- [ ] Volver a importar solo los cambios de escenas, para mantener ambos programas al día.
- [ ] Streamlabs Desktop: colecciones locales y archivos `.overlay` (hay que estudiar el formato).

## Interacción en directo

- [x] Atajos globales de teclado y push-to-talk.
- [x] Atajos configurables para cualquier acción.
- [ ] Stream Deck y API WebSocket, compatible con obs-websocket si es viable.
- [ ] Mando desde el móvil en la red local.
- [ ] Controles MIDI.
- [ ] Cámara virtual (Discord, Zoom).
- [ ] Proyector a pantalla completa o ventana en un segundo monitor.
- [x] Chat en su propia ventana.
- [ ] Ventanas acoplables para el mezclador y los eventos.

## Chat y plataformas

- [x] Chat de Kick, sólo lectura (SPEC 24).
- [ ] Chat de TikTok, si la plataforma lo permite.
- [ ] Panel de eventos (seguidores, suscripciones, donaciones, raids).
- [ ] Alertas propias editables, sin depender de una página externa.
- [ ] Puntos de canal, encuestas y predicciones de Twitch.
- [ ] Crear clips desde la app.
- [x] Moderación rápida desde el panel, en Twitch.
- [x] Espectadores en total y por plataforma.
- [ ] Lectura del chat por voz.
- [ ] Título y categoría para todas las plataformas a la vez.

## General

- [ ] Asistente de primer arranque: cuenta, cámara, micrófono, calidad e importación.
- [ ] Copia de seguridad automática. Guardarla y restaurarla a mano ya se puede (Ajustes → General).
- [ ] Temas, tamaño de la interfaz y disposición de paneles.
- [ ] Iniciar con Windows, minimizar a la bandeja y confirmar antes de cerrar en directo.
- [ ] Más idiomas.
- [ ] Accesibilidad: teclado, lector de pantalla y contraste.
- [ ] Resumen al terminar el directo: duración, frames perdidos, bitrate y marcadores.
- [ ] Botón para exportar un diagnóstico sin datos privados.
- [ ] Modo privacidad: ocultar claves y pantalla con un atajo.

## Rendimiento

- [ ] Volver a medir frente a OBS. La tabla del README da 46 % de un núcleo frente a 32 % de OBS, con cerca de la mitad en el overlay de WebView2.
- [ ] Bajar el coste del overlay de WebView2.
- [ ] Perfilar el proceso principal con ETW/WPR (captura, compositor, codificador y audio).
- [x] Script de medición reproducible (`scripts/bench.ps1`) para detectar regresiones.
- [ ] Revisar el número de hilos (206 en la última medición publicada).
- [ ] Quitar el fondo: el objetivo era subir menos de 5 puntos de CPU y sube unos 10. Ideas: segmentar un frame de cada dos a 60 fps, entrada en GPU sin pasar por CPU, modelo fp16.
- [x] Modo de bajo consumo para jugar: preview a 5 fps con un juego a pantalla completa.

## Estructura

- [ ] Partir los archivos grandes: `engine/compositor.rs`, `config.rs`, `ui/main_view.rs`, `ui/dialogs.rs`.
- [ ] Cadena de filtros (audio y vídeo) como módulos independientes, para añadir uno sin tocar el motor.
- [ ] Versionar el formato de configuración antes de tener paquetes compartidos.
- [ ] Limpiar los restos de macOS en comentarios y nombres (numeración de botones del ratón, «Accesibilidad», `replayd`).
- [ ] Intentar subir al proyecto original los parches de GPUI de `vendor/`.

## Pendiente del port a Windows

El port funciona. Esto es lo que quedó sin hacer:

- [ ] Incluir la fuente redondeada (Nunito). Hoy solo se usa si está instalada.
- [ ] Ocultar el borde de captura en Windows 10 (`GraphicsCaptureAccess::RequestAccessAsync`). Hace falta un Windows 10 para probarlo.
- [ ] Estado térmico real. Hoy siempre es `Nominal`.
- [ ] Lectura asíncrona de la cámara (`IMFSourceReaderCallback`).
- [x] Detectar micrófonos al conectarlos por notificaciones, no por sondeo.
- [ ] Lo mismo con las cámaras.
- [ ] Prueba de larga duración emitiendo a un servidor RTMP local.
- [ ] Probar en vivo la recuperación ante un TDR real y el cambio de salida de audio predeterminada.
- [ ] Firmar el ejecutable. El script ya lo admite; falta el certificado.
- [ ] Instalador (opcional).
