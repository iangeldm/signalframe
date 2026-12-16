# Roadmap

Objetivo: una app de directo optimizada, bien estructurada, que consuma muy poco y que cubra lo que necesita cualquier persona que hace streaming.

Quedan fuera de esta lista las licencias, la publicación y lo relacionado.

## Orden propuesto

1. Corregir los errores conocidos y medir la CPU de nuevo.
2. Atajos globales.
3. Audio: cadena de filtros, audio por aplicación, monitoreo y retardo de sincronía.
4. Paquetes de escenas (exportar e importar).
5. Importar OBS desde la interfaz y, después, Streamlabs.
6. Replay buffer.
7. Más fuentes y más opciones por fuente.
8. El resto.

Reglas para todo lo nuevo:

- Lo que no se usa no consume: cada filtro, fuente o función solo gasta recursos mientras está activa.
- Cada ajuste tiene un valor por defecto que funciona y un botón para restaurarlo. Lo avanzado va plegado.
- Los archivos grandes se parten cuando se toque su zona, no todos a la vez.

## Errores conocidos

- [ ] El selector de codificador muestra «Apple VT H.264 / HEVC» (`EncoderKind::label` en `config.rs`). Debe mostrar el codificador real de Windows (NVENC, Quick Sync, AMF o software).

## Audio

### Entradas y mezcla

- [ ] Varios micrófonos o entradas de audio, cada uno con su nombre.
- [ ] Audio por aplicación (juego, Discord, música por separado). La captura por proceso ya existe en `crates/platform/src/capture_win.rs`; falta exponerla como fuente.
- [ ] Monitoreo en auriculares, con salida elegible y modo por pista (solo oír, solo emitir o ambos).
- [ ] Retardo de sincronía por entrada (cámara frente a micrófono), con un asistente que lo calcule con una palmada.
- [ ] Balance (paneo), paso a mono e inversión de fase por entrada.
- [ ] Pistas de audio: elegir qué va al directo, a la grabación y al clip (por ejemplo, música fuera del VOD).
- [ ] Mezcla distinta por escena (volúmenes y silencios).

### Cadena de filtros

Filtros que se añaden, ordenan, activan y desactivan por entrada. Hoy solo hay filtro de graves y compresor fijos.

- [ ] Ganancia.
- [ ] Supresión de ruido (ligera y con modelo de IA).
- [ ] Puerta de ruido y expansor.
- [ ] Compresor con umbral, ratio, ataque, liberación y ganancia de salida.
- [ ] Limitador.
- [ ] Ecualizador (de 3 bandas y paramétrico).
- [ ] De-esser.
- [ ] Reducción de eco (para quien usa altavoces).
- [ ] Ducking: la música baja sola cuando hablas.
- [ ] Efectos de voz (tono, reverberación).
- [ ] Plugins VST3.
- [ ] Presets de micrófono (voz natural, radio, sala ruidosa) y presets propios.

### Control y avisos

- [ ] Asistente de micrófono: graba unos segundos y propone ganancia y filtros.
- [ ] Medidor de sonoridad (LUFS) con objetivo recomendado.
- [ ] Aviso si el micro satura, lleva tiempo en silencio o hablas silenciado.
- [ ] Grabar una prueba de voz y escucharla antes del directo.
- [ ] Soundboard con atajos globales.

## Vídeo y salida

- [ ] Resolución de salida distinta de la del lienzo, con filtro de escalado elegible.
- [ ] Resolución y fps personalizados.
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

- [ ] Replay buffer (guardar los últimos N segundos).
- [ ] Grabación multipista.
- [ ] Pausar y reanudar.
- [ ] Plantilla para el nombre de archivo y carpetas por fecha o juego.
- [ ] Dividir por duración o tamaño.
- [ ] Grabar también el lienzo vertical.
- [ ] Capturas de pantalla del programa con un atajo.
- [ ] Marcadores durante el directo, con archivo de tiempos para editar.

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
- [ ] Chroma key y clave de color.
- [ ] Brillo, contraste, saturación, tono, gamma y LUT.
- [ ] Desenfoque, pixelado y nitidez.
- [ ] Fondo desenfocado o sustituido en la cámara, no solo recortado.
- [ ] Encuadre automático que sigue la cara.
- [ ] Modos de fusión y máscara desde una imagen.
- [ ] Animación de entrada y salida por fuente.
- [ ] Copiar y pegar filtros entre fuentes.

## Escenas y transiciones

- [ ] Modo estudio (preparar una escena antes de mostrarla).
- [ ] Más transiciones: deslizar, zoom y vídeo de transición (stinger).
- [ ] Transición distinta por escena.
- [ ] Miniaturas de escenas en una vista múltiple.
- [ ] Escenas de plantilla: «Empezamos pronto», «Ahora vuelvo», «Fin».
- [ ] Perfiles y colecciones de escenas, para cambiar de configuración completa.
- [ ] Cambio automático de escena según la ventana activa.
- [ ] Automatizaciones: «al empezar el directo», «al llegar a cero la cuenta atrás», «a tal hora».

## Paquetes de escenas (exportar e importar)

Un solo archivo comprimido (`.sfpack`, un ZIP por dentro) para pasar un montaje a otro PC o compartirlo como preset.

Contenido:

- [ ] Escenas, fuentes, posiciones, filtros, efectos y transiciones.
- [ ] Imágenes, vídeos, sonidos, tipografías y HTML local usados por las fuentes.
- [ ] Ajustes de vídeo, audio, salida, atajos y estilos de chat, cada bloque seleccionable.
- [ ] Manifiesto con versión, autor, descripción y vista previa.

Exportar:

- [ ] Elegir qué escenas y qué ajustes incluir.
- [ ] Reunir los archivos y usar rutas relativas dentro del paquete.
- [ ] No incluir nunca claves de emisión, tokens ni cuentas.
- [ ] Avisar de las URL de navegador que puedan llevar un token (alertas) y permitir quitarlas.
- [ ] Avisar de tipografías que no se deban redistribuir.

Importar:

- [ ] Arrastrar el archivo a la ventana o abrirlo con doble clic.
- [ ] Vista previa del contenido antes de aplicar nada.
- [ ] Asistente para elegir la cámara, el micrófono y la pantalla de este equipo.
- [ ] Ajustar el montaje si la resolución es distinta.
- [ ] Añadir como colección nueva o sustituir, con copia de seguridad previa.
- [ ] Tratar el paquete como no confiable: validar rutas y tamaños al descomprimir y pedir confirmación para páginas web y archivos HTML.

## Importar desde OBS y Streamlabs

OBS ya se puede importar por línea de órdenes (`--import-obs`, con `--dry-run`).

- [ ] Asistente en la interfaz, también en el primer arranque, con el informe de lo que no se pudo traer.
- [ ] Elegir perfil y colección, y añadir sin sustituir lo que ya hay.
- [ ] Traer lo que hoy se omite: grupos, escenas anidadas, listas VLC, captura de audio de aplicación y la mayoría de los filtros.
- [ ] Volver a importar solo los cambios de escenas, para mantener ambos programas al día.
- [ ] Streamlabs Desktop: colecciones locales y archivos `.overlay` (hay que estudiar el formato).

## Interacción en directo

- [ ] Atajos globales de teclado y push-to-talk. Hoy solo los botones extra del ratón funcionan con la app en segundo plano.
- [ ] Atajos configurables para cualquier acción.
- [ ] Stream Deck y API WebSocket, compatible con obs-websocket si es viable.
- [ ] Mando desde el móvil en la red local.
- [ ] Controles MIDI.
- [ ] Cámara virtual (Discord, Zoom).
- [ ] Proyector a pantalla completa o ventana en un segundo monitor.
- [ ] Ventanas acoplables: chat, mezclador y eventos, también por separado.

## Chat y plataformas

- [ ] Chat de Kick y TikTok, donde la plataforma lo permita.
- [ ] Panel de eventos (seguidores, suscripciones, donaciones, raids).
- [ ] Alertas propias editables, sin depender de una página externa.
- [ ] Puntos de canal, encuestas y predicciones de Twitch.
- [ ] Crear clips desde la app.
- [ ] Moderación rápida desde el panel.
- [ ] Lectura del chat por voz.
- [ ] Título y categoría para todas las plataformas a la vez.

## General

- [ ] Asistente de primer arranque: cuenta, cámara, micrófono, calidad e importación.
- [ ] Copia de seguridad automática de la configuración y restauración.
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
- [ ] Script de medición reproducible (`scripts/bench.ps1`) para detectar regresiones.
- [ ] Revisar el número de hilos (206 en la última medición publicada).
- [ ] Quitar el fondo: el objetivo era subir menos de 5 puntos de CPU y sube unos 10. Ideas: segmentar un frame de cada dos a 60 fps, entrada en GPU sin pasar por CPU, modelo fp16.
- [ ] Modo de bajo consumo para jugar: preview apagado y prioridad para el juego.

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
- [ ] Detectar cámaras y micrófonos al conectarlos por notificaciones, no por sondeo.
- [ ] Prueba de larga duración emitiendo a un servidor RTMP local.
- [ ] Probar en vivo la recuperación ante un TDR real y el cambio de salida de audio predeterminada.
- [ ] Firmar el ejecutable. El script ya lo admite; falta el certificado.
- [ ] Instalador (opcional).
