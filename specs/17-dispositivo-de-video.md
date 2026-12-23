# SPEC 17 — «Dispositivo de vídeo» en vez de «Cámara»

> **Estado:** Implementado
> **Depende de:** —
> **Fecha:** 2026-12-23
> **Objetivo:** Que se entienda que esa fuente también sirve para capturadoras.

## Alcance

**Dentro:**

- Nombre del tipo de fuente en el menú de añadir, en el diálogo de elegir dispositivo y en la lista de fuentes.
- En inglés, «Video device».
- El diálogo aclara «Cámara o capturadora» bajo cada dispositivo.

**Fuera:**

- El nombre de las fuentes que ya existen: es del usuario.
- `SourceKind::Camera` en el código y en `config.json`.

## Decisiones

- **Sólo cambian los textos.** Renombrar el tipo guardado rompería los perfiles anteriores sin ganar nada.

## Criterios de aceptación

- [x] El tipo se llama «Dispositivo de vídeo» en todos los sitios donde se elige.
- [x] Un perfil anterior carga igual.
