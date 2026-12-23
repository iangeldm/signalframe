---
name: SignalFrame
description: App de escritorio para emitir en directo, en negro, con controles blancos y rojo para lo importante.
colors:
  stage: "#000000"
  surface: "#0C0C0C"
  fill: "#1F1F1F"
  border: "#242424"
  switch-off: "#6B6B6B"
  text-muted: "#A3A3A3"
  text: "#F5F5F5"
  control: "#F5F5F5"
  control-hover: "#DCDCDC"
  control-pressed: "#C4C4C4"
  on-control: "#0A0A0A"
  on-control-muted: "#525252"
  brand: "#E50B16"
  brand-hover: "#FF1F2A"
  brand-pressed: "#8E050C"
  live: "#FF3B47"
  warning: "#FF9BA1"
typography:
  body:
    fontFamily: "Segoe UI, system-ui, sans-serif"
    fontSize: "13px"
rounded:
  sm: "6px"
  lg: "10px"
spacing:
  block-gap: "2px"
  stage-padding: "18px"
components:
  button-important:
    backgroundColor: "{colors.brand}"
    textColor: "#FFFFFF"
    rounded: "{rounded.sm}"
    height: "36px"
  button-secondary:
    backgroundColor: "{colors.control}"
    textColor: "{colors.on-control}"
    rounded: "{rounded.sm}"
  row-selected:
    backgroundColor: "{colors.control}"
    textColor: "{colors.on-control}"
    rounded: "{rounded.sm}"
  settings-block:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    rounded: "{rounded.sm}"
---

# Design System: SignalFrame

## Overview

Interfaz oscura para una herramienta de directo: el vídeo manda y la interfaz se aparta.
Negro en el área de trabajo, un solo gris para las superficies, blanco para operar y rojo
(el del logo) para lo que no admite despistes.

- Un gris de superficie, uno de relleno y uno de borde. No se añaden tonos intermedios.
- Sin degradados ni sombras para separar secciones.
- Cada color se escribe una sola vez, en `src/ui/mod.rs` (`palette` y `apply_theme`).

## Colors

### Primary
- **Blanco de control** (`#F5F5F5`): selección, interruptores, sliders, niveles de audio y
  botones secundarios. Encima, texto `#0A0A0A` y secundario `#525252`.
- **Rojo de marca** (`#E50B16`): acciones importantes (Iniciar transmisión, Detener grabación,
  Actualizar) y caja de selección. Texto blanco encima.

### Secondary
- **Rojo en directo** (`#FF3B47`): texto e indicadores sobre negro (en vivo, errores, saturación).
- **Rosa de aviso** (`#FF9BA1`): advertencias. No hay verdes ni amarillos.

### Neutral
- **Área de trabajo** (`#000000`): preview y fondo del contenido de Ajustes.
- **Superficie** (`#0C0C0C`): ventana, barras, paneles, diálogos, menús y bloques.
- **Relleno** (`#1F1F1F`): hover, etiquetas y controles agrupados.
- **Borde** (`#242424`): bordes, divisores, borde de campos y botón pulsado.
- **Texto** (`#F5F5F5`) y **texto secundario** (`#A3A3A3`).
- **Interruptor apagado** (`#6B6B6B`), con el pulgar `#0A0A0A`.

**Regla del gris único.** Toda superficie usa `#0C0C0C`; todo borde, `#242424`.

## Typography

Fuente del sistema (Segoe UI), base 13 px. Texto en seminegrita sobre botones y filas de fondo
sólido. Títulos de panel en mayúsculas, pequeños y en seminegrita. Cifras tabulares en la barra
de estado y los contadores. Glifos de ventana: Segoe Fluent Icons (Windows 11) o Segoe MDL2
Assets (Windows 10), 10 px.

## Layout

- Barra superior de 40 px, preview flexible, panel inferior de 268 px (redimensionable) y barra
  de estado de 28 px.
- Panel inferior en columnas: Escenas, Fuentes, Mezclador, Destinos y Controles.
- Los paneles con desplazamiento dejan a la derecha el hueco de la barra (`SCROLL_GUTTER`): nunca
  tapa un botón ni un interruptor.
- Ajustes: diálogo de 880 × 640 px con barra lateral de 208 px. La barra lleva el buscador y las
  secciones agrupadas por tarea. Buscando, el cuerpo enseña los ajustes que coinciden de todas.
- Filtros de audio: lista a la izquierda, en el orden en que se aplican; el elegido, a la derecha.

## Elevation & Depth

Profundidad por tono: negro detrás, superficie delante. La sombra queda para lo que flota
(menús, diálogos, arrastre).

## Shapes

Radio de 6 px en controles, filas y bloques; 10 px en diálogos. Bordes de 1 px solo para separar
zonas grandes.

## Components

- **Botón importante:** rojo sólido, hover `#FF1F2A`. El de transmisión se mantiene pulsado y se
  oscurece de izquierda a derecha con `#8E050C`.
- **Botón secundario:** blanco, hover `#DCDCDC`, pulsado `#C4C4C4`. Deshabilitado pasa a contorno.
- **Botón de contorno:** lo que se usa menos que lo de al lado (pausa, repetición). Pasa a blanco
  mientras está en marcha.
- **Botón fantasma** (iconos de barra y panel): transparente, hover `#1F1F1F`.
- **Desplegables y campos:** oscuros, borde `#242424`. No son botones blancos.
- **Fila seleccionada:** fondo blanco; texto, iconos y botones internos pasan a oscuro.
- **Bloques de Ajustes:** un bloque `#0C0C0C` sin borde por ajuste, con 2 px de separación.
  Nombre y explicación a la izquierda, control a la derecha; un control ancho va debajo. Las piezas
  están en `src/ui/settings/rows.rs`.
- **Avanzado:** lo que casi nadie toca va plegado en un bloque que resume lo que hay puesto.
- **Estado vacío:** dice qué falta y ofrece el botón para empezar.
- **Barra de título:** botones de 46 px de ancho y toda la altura; cerrar con hover `#C42B1C`.
  El hueco central arrastra la ventana.

## Do's and Don'ts

### Do:
- **Do** reutilizar `palette::panel()`, `row_hover()` y `border()`.
- **Do** cambiar el color del texto y los iconos al poner fondo blanco.
- **Do** reservar `#E50B16` para acciones importantes.

### Don't:
- **Don't** añadir un gris nuevo sin sustituir uno de los existentes.
- **Don't** usar el rojo para hover o decoración.
- **Don't** poner borde alrededor de los bloques de Ajustes.
- **Don't** poner controles sobre la zona de arrastre de la barra de título.
