# SPEC 11 — Integración continua, paquete y versión 0.6.0

> **Estado:** Implementado
> **Depende de:** SPEC 10
> **Fecha:** 2026-12-16
> **Objetivo:** Probar cada cambio automáticamente y dejar un paquete que funcione en un Windows limpio.

Spec retroactivo, reconstruido del historial de git. Commits: 5fbdd67, ac0e7d3, ea5548d, 7f061cd, 2a227cc, b85e50c, eee2a10.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- Runtime de Visual C++ junto al ejecutable y empaquetado con `--locked`.
- CI con clippy y pruebas; la release depende de ella.
- WARP sin soporte de vídeo y pruebas de codificador omitidas sin GPU.
- Capturas de la web en WebP, documentación de Windows y versión 0.6.0.

**Fuera:**

- Firma del ejecutable e instalador.

## Modelo de datos

`cfg(no_hw_encoder)` y `SIGNALFRAME_WARP=1` en la CI.

## Plan de implementación

1. Empaquetar el runtime.
2. Crear `.github/workflows/ci.yml`.
3. Corregir WARP y omitir pruebas de hardware.
4. Documentar y fijar la versión.

## Criterios de aceptación

- [x] Las imágenes de la web bajan de 2,7 MB a 0,35 MB.
- [ ] La CI está en verde en GitHub (comprobar).

## Decisiones

- **Sí:** las pruebas de hardware se ejecutan solo en local.

## Lo que no está en este spec

- Firma del ejecutable e instalador.
