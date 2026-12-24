# SPEC 04 — Icono de GitHub con estrellas

> **Estado:** Implementado
> **Depende de:** SPEC 02
> **Fecha:** 2026-12-24
> **Objetivo:** Mostrar en la barra el icono de GitHub y cuántas estrellas tiene el repositorio.

Spec retroactivo, escrito después de implementar. Un criterio marcado se comprobó al terminar el trabajo; uno sin marcar no se ha comprobado.

## Alcance

**Dentro:**

- Icono y número en la barra de la web y en la del manual, también en móvil.
- Número pedido al compilar y actualizado en el navegador.
- Texto para lectores de pantalla con el número.

**Fuera:**

- Dar la estrella desde la web.

## Modelo de datos

- `src/libs/github.ts`: `fetchStars`, `getBuildStars` y `formatStars`.
- `signalframe_stars` en `sessionStorage` guarda el número y la hora.

## Plan de implementación

1. Pedir el número a la API pública de GitHub, una vez por compilación.
2. Crear `GitHubStars.astro` y ponerlo en la barra.
3. Actualizarlo en el navegador.

## Criterios de aceptación

- [x] El número coincide con el del repositorio.
- [x] Con GitHub bloqueado se conserva el número de la compilación.
- [x] La barra cabe en 340 px.

## Decisiones

- **Se vuelve a pedir cada diez minutos como mucho:** GitHub permite 60 peticiones por hora sin cuenta.
- **Si no hay número, solo se ve el icono.** Nunca se muestra uno inventado.
- **En móviles estrechos se oculta el nombre,** no la descarga ni el icono.
