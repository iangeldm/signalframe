# SPEC 20 — Ver en vertical sin activarlo

> **Estado:** Implementado
> **Depende de:** —
> **Fecha:** 2026-12-23
> **Objetivo:** Ver y colocar la escena en vertical sin activar la emisión vertical.

## Alcance

**Dentro:**

- Botón con un móvil en la barra superior, visible mientras el lienzo vertical está apagado en Ajustes.
- Al pulsarlo se ven los dos lienzos y se edita el vertical. Se puede dejar sólo uno a la vista, como siempre.
- Las fuentes sin posición vertical reciben una, encajada en ese lienzo.

**Fuera:**

- Emitir o grabar en vertical: sigue siendo cosa de Ajustes → Vídeo.
- Recordar entre sesiones que se estaba viendo.

## Decisiones

- **`vertical.enabled` no se toca.** De él dependen los destinos; así, mirar no puede cambiar lo que se emite.
- **Lo colocado se conserva.** Al activar el vertical más tarde, las fuentes están donde las dejaste.
- **Al cerrarlo, el motor deja de componerlo.** Sólo gasta GPU mientras se ve.
- **Activar el vertical en Ajustes apaga este modo**, y el botón desaparece: ya no hace falta.

## Criterios de aceptación

- [x] Se ve y se edita el lienzo vertical con la emisión vertical apagada.
- [x] Los destinos y su lienzo no cambian.
- [x] Una fuente añadida mientras se ve tiene posición vertical.
- [x] Al cerrarlo se vuelve al lienzo principal.
