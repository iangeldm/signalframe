# SPEC 01 — Port base a Windows

> **Estado:** Implementado
> **Depende de:** —
> **Fecha:** 2026-12-09
> **Objetivo:** Sustituir los frameworks de macOS por APIs de Windows sin cambiar la lógica del motor.

Spec retroactivo, reconstruido del historial de git. Commits: 22b0148, 63b24d0, c96395d, d7239bd.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Por qué

El proyecto del que parte el fork (Midulive) solo funcionaba en macOS. Punto del fork: commit 36a3769.

## Alcance

**Dentro:**

- Dispositivo Direct3D 11 compartido y buffers NV12/BGRA en GPU; shaders de Metal a HLSL.
- Tarjetas, texto e imágenes con Direct2D, DirectWrite y WIC.
- Captura: Windows.Graphics.Capture, WASAPI y Media Foundation.
- Codificación H.264/HEVC por hardware y AAC con Media Foundation; escalado en GPU.
- Audio del sistema sin el propio proceso.
- Ratón global, energía, CPU, memoria, disco, idioma y uso de GPU.
- UI con atajos Ctrl, menú en la barra de título y textos de Windows.
- Icono, versión del ejecutable, empaquetado con PowerShell, documentación y web.

**Fuera:**

- Fuente de navegador (SPEC 02), quitar fondo (SPEC 04) y preview sin copias (SPEC 05).

## Modelo de datos

Se conservan los datos de macOS en `config.rs`. Las configuraciones con AAC a 256 kbps pasan a 192 kbps. En ese momento los tipos de `crates/platform` mantenían los nombres de Apple (renombrados en SPEC 10).

## Plan de implementación

1. Reemplazar la capa `crates/platform` por Windows con la misma API.
2. Escalar la entrada del codificador en GPU y excluir el audio propio.
3. Añadir icono, versión, scripts, documentación y web.
4. Dejar escrito el trabajo pendiente del port.

## Criterios de aceptación

- [x] La app compila, arranca y muestra la interfaz completa en Windows 11.
- [x] `cargo test --workspace` pasaba 266 pruebas.
- [x] `--selftest` compone, graba MP4 y el HEVC/AAC se valida con ffprobe.

## Decisiones

- **Sí:** solo Windows, sin `#[cfg]` dobles.
- **Sí:** Direct3D 11 y Media Foundation, sin ffmpeg.
- **Sí:** todo el `unsafe` en `crates/platform`; `src/` usa `#![forbid(unsafe_code)]`.
- **No:** AAC a 256 kbps; el codificador de Windows llega a 192.

## Lo que no está en este spec

- Fuente de navegador (SPEC 02), quitar fondo (SPEC 04) y preview sin copias (SPEC 05).
