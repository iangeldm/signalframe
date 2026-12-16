# SPEC 07 — Integrar Midulive 0.1.0 a 0.4.0

> **Estado:** Implementado
> **Depende de:** SPEC 06
> **Fecha:** 2026-12-15
> **Objetivo:** Traer los cambios del proyecto original sin perder la implementación de Windows.

Spec retroactivo, reconstruido del historial de git. Commits: 7c450d1 (trae 36a3769..577a8e7, de midudev y colaboradores).
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- Recorte de copias y reciclado de capas en el compositor.
- Alertas de Twitch en vivo, transiciones del chat y caché asíncrona de imágenes.
- Lo portable del upstream: Facebook, ajustes rediseñados, novedades tras actualizar y refactors.

**Fuera:**

- Optimizaciones de Metal y CoreImage, ocultar notificaciones e instalador firmado de macOS.

## Modelo de datos

El ajuste de ocultar notificaciones se conserva para que carguen perfiles antiguos.

## Plan de implementación

1. Hacer merge.
2. Conservar el renderizador Direct3D y portar el fundido vertical a HLSL.
3. Añadir a `platform` los helpers que pide el código nuevo.

## Criterios de aceptación

- [ ] Pruebas y selftest tras el merge (no registrado en el commit).

## Decisiones

- **Sí:** merge en lugar de reescribir los cambios.
- **No:** portar lo exclusivo de macOS.

## Lo que no está en este spec

- Optimizaciones de Metal y CoreImage, ocultar notificaciones e instalador firmado de macOS.
