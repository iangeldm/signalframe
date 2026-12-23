# SPEC 33 — Cambiar lo que muestra una fuente

> **Estado:** Implementado
> **Depende de:** SPEC 17
> **Fecha:** 2026-12-23
> **Objetivo:** Poner otra pantalla, ventana, cámara o archivo en una fuente sin volver a crearla.

## Alcance

**Dentro:**

- **Pantalla y ventana:** selector en las propiedades, con «Actualizar la lista». Si la ventana se cerró, lo dice y deja elegir otra.
- **Imagen y vídeo:** botón «Cambiar…» que abre el selector de archivos. La ruta se puede seguir escribiendo.
- **Navegador:** botón «Archivo…» para una página local.
- **Dispositivo de vídeo:** el selector que ya había; ahora el nombre también sigue al dispositivo.
- Se aceptan vídeos WMV y AVI, que el aviso ya anunciaba.

**Fuera:**

- Convertir una fuente en otra de distinto tipo (una imagen en una cámara, por ejemplo).
- Volver a encontrar sola una ventana al reabrir su programa.

## Decisiones

- **Se conserva todo lo demás:** posición, tamaño, recorte, opacidad y efectos. Otra proporción se encaja en la caja, sin deformarse.
- **El nombre sólo cambia si era el automático** (el de la pantalla, la ventana, el dispositivo o el archivo anterior). Uno puesto a mano se respeta.
- **Un archivo que no se puede leer no sustituye al actual:** se avisa y la fuente queda igual. Lo mismo al añadir una imagen.
- **Es un cambio de la escena:** se puede deshacer.

## Criterios de aceptación

- [x] Cambiar la imagen conserva posición, tamaño, opacidad y efectos, y se puede deshacer.
- [x] Un archivo ilegible no cambia nada.
- [x] Una fuente con su ventana cerrada pasa a capturar otra.
- [x] El menú de pantallas enseña las conectadas y marca la actual.
- [x] Un AVI y un WMV se reproducen.
