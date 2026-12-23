# SPEC 19 — Duración libre de la repetición

> **Estado:** Implementado
> **Depende de:** SPEC 14
> **Fecha:** 2026-12-23
> **Objetivo:** Guardar los últimos segundos que quieras, no sólo una duración fija.

## Alcance

**Dentro:**

- Cualquier duración de 5 a 900 s, escrita en segundos («90») o minutos («1:30»). Por defecto, 30 s.
- Menú junto al botón «Repetición» con las duraciones habituales y «Otra duración…».
- Lo mismo en Ajustes → Escenas y juego.
- Memoria estimada con tu bitrate, y aviso de cuánto cabe si se pasa del tope de 768 MB.

**Fuera:**

- Guardar la repetición en disco en vez de en memoria.
- Subir el tope de memoria.

## Decisiones

- **Cambiar la duración no borra lo guardado.** Antes se reiniciaba la repetición; ahora se ajusta en marcha y lo que sobra se suelta en el siguiente keyframe.
- **Se avisa, no se bloquea.** Si no cabe todo, se guarda lo que quepa, como ya hacía el búfer.
- **Un valor no válido no cierra el diálogo.** Explica el rango permitido.

## Criterios de aceptación

- [x] Se puede escribir una duración y aparece marcada en el menú.
- [x] Los perfiles anteriores conservan la suya.
- [x] Alargar o acortar en marcha conserva lo último guardado.
