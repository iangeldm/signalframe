# SPEC 03 — IDs de pantalla estables e importación de OBS en Windows

> **Estado:** Implementado
> **Depende de:** SPEC 01
> **Fecha:** 2026-12-09
> **Objetivo:** Recordar cada pantalla entre reinicios e importar las fuentes de un OBS de Windows.

Spec retroactivo, reconstruido del historial de git. Commits: 06c10df.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- UUID de pantalla basado en `monitorDevicePath`; los antiguos `\\.\DISPLAYn` se actualizan.
- Importación de fuentes WASAPI, monitor, ventana, juego, DirectShow y texto GDI+.
- `SetMinUpdateInterval` en Windows 11 24H2+.
- Nombre de micrófonos desconectados y aviso del ratón solo si falla el gancho.

**Fuera:**

- Importación desde la interfaz, grupos, escenas anidadas, VLC y captura de aplicación.

## Modelo de datos

`SourceKind::Display { display_id, uuid }` en `config.rs`.

## Plan de implementación

1. Cambiar el identificador de pantalla.
2. Ampliar `src/obs_import.rs` a los IDs de Windows.
3. Ajustes menores de paridad.

## Criterios de aceptación

- [x] La prueba `imports_obs_sources_from_windows` cubre los IDs de Windows.
- [ ] Una pantalla conserva su fuente tras cambiar el orden de los monitores (no registrado).

## Decisiones

- **Sí:** `monitorDevicePath`, coincide con `monitor_id` de OBS.
- **No:** `\\.\DISPLAYn`, cambia al reordenar.

## Lo que no está en este spec

- Importación desde la interfaz, grupos, escenas anidadas, VLC y captura de aplicación.
