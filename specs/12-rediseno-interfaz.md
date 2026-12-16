# SPEC 12 — Rediseño en negro, blanco y rojo

> **Estado:** Implementado
> **Depende de:** SPEC 11
> **Fecha:** 2026-12-16
> **Objetivo:** Dar a la app un sistema visual propio y consumir menos en segundo plano.

Spec retroactivo, reconstruido del historial de git. Commits: 0e586a8, 86a8e19, 8025ad3, d9a3c0c.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- Interfaz en negro con controles blancos y rojo para lo importante.
- Botones de ventana nativos y zona de arrastre.
- Preview eco a 15 fps con la ventana en segundo plano.
- `DESIGN.md` con el sistema visual.

**Fuera:**

- Temas elegibles por el usuario.

## Modelo de datos

Colores definidos en `src/ui/mod.rs` (`palette` y `apply_theme`).

## Plan de implementación

1. Arreglar la barra de título.
2. Bajar el preview en segundo plano.
3. Rediseñar la interfaz.
4. Documentar el diseño.

## Criterios de aceptación

- [x] Los colores se escriben una sola vez, en `src/ui/mod.rs`.
- [ ] Botones de ventana y arrastre comprobados a mano (no registrado).

## Decisiones

- **No:** degradados ni sombras para separar secciones.

## Lo que no está en este spec

- Temas elegibles por el usuario.
