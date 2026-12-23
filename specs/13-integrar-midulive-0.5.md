# SPEC 13 — Integrar Midulive 0.5.0

> **Estado:** Implementado
> **Depende de:** SPEC 07
> **Fecha:** 2026-12-22
> **Objetivo:** Traer lo pendiente de Midulive hasta la 0.5.0, adaptado a Windows.

## Alcance

**Dentro:**

- LinkedIn Live como destino.
- Resoluciones y fps que ofrece cada cámara, con la que está en uso.
- No dibujar las capas tapadas por un vídeo opaco a lienzo completo.
- Listar ventanas sin título (cliente de League of Legends).
- Vuelta al codificador que funcione si HEVC no está disponible.

**Fuera:**

- macOS 15 como mínimo, versión para Intel, su firma y su web: no aplican a Windows.

## Decisiones

- **Sí:** merge, para que la próxima integración parta de aquí.
- **No:** adoptar el número de versión de Midulive; SignalFrame lleva el suyo.
