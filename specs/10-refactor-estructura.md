# SPEC 10 — Partir archivos grandes y quitar nombres de Apple

> **Estado:** Implementado
> **Depende de:** SPEC 09
> **Fecha:** 2026-12-16
> **Objetivo:** Hacer el código más fácil de mantener sin cambiar su comportamiento.

Spec retroactivo, reconstruido del historial de git. Commits: f71fffd, 7037050.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- Bucle de render, paneles de la vista principal y pruebas del motor en módulos propios.
- Módulos renombrados: `cv` a `buffer`, `cg` a `draw`, `vt` a `encoder`, entre otros.
- Clippy sin avisos.

**Fuera:**

- Partir `compositor.rs`, `config.rs` y `dialogs.rs`.

## Modelo de datos

Sin cambios.

## Plan de implementación

1. Mover código a `engine/core/` y `ui/main_view/`.
2. Renombrar módulos y tipos.

## Criterios de aceptación

- [ ] `cargo test` y clippy en verde en este punto (no registrado; la CI llegó en SPEC 11).

## Decisiones

- **Sí:** refactor sin cambios de comportamiento.

## Lo que no está en este spec

- Partir `compositor.rs`, `config.rs` y `dialogs.rs`.
