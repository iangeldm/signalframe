# SPEC 18 — Chat a la izquierda o a la derecha

> **Estado:** Implementado
> **Depende de:** —
> **Fecha:** 2026-12-23
> **Objetivo:** Poner el panel del chat en el lado del preview que prefieras.

## Alcance

**Dentro:**

- Botón en la cabecera del panel que lo pasa al otro lado.
- El lado se recuerda (`UiSettings::chat_left`). Por defecto, a la derecha, como hasta ahora.

**Fuera:**

- Arrastrar el panel o ponerlo encima o debajo del preview.
- Sacarlo a otra ventana: va en otro spec.

## Decisiones

- **Un botón en vez de un ajuste.** Se usa donde se ve el resultado; el icono muestra el lado al que va.
- **El panel es el mismo.** Sólo cambia el orden de la fila: no se pierde el desplazamiento ni lo escrito.

## Criterios de aceptación

- [x] El botón mueve el panel y el borde queda del lado del preview.
- [x] Los perfiles anteriores lo siguen viendo a la derecha.
- [x] Seleccionar y mover fuentes funciona igual en los dos lados.
