# SPEC 16 — Nombre en la barra de tareas

> **Estado:** Implementado
> **Depende de:** —
> **Fecha:** 2026-12-23
> **Objetivo:** Que Windows muestre «SignalFrame» al pasar el ratón por la barra de tareas y en Alt+Tab.

## Alcance

**Dentro:**

- Título de la ventana principal. La causa del fallo era que `TitleBar::window_options()` la abre con `title: None`.
- Identidad de la app ante Windows (`set_app_identity`), para que sus ventanas se agrupen juntas.
- `ui::window_options(título)`, para que cualquier ventana nueva tenga nombre.

**Fuera:**

- Escena o tiempo en directo dentro del título.

## Decisiones

- **La barra de título no cambia de aspecto.** La sigue pintando la app; el título sólo lo usa el sistema.
- **Identificador fijo `SignalFrame.SignalFrame`**, sin versión: así un acceso anclado sirve tras actualizar.

## Criterios de aceptación

- [x] La ventana se abre con el título «SignalFrame».
- [x] La barra de título propia sigue siendo transparente para Windows.
