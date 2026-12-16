# SPEC 05 — Preview sin copias y decodificación en GPU

> **Estado:** Implementado
> **Depende de:** SPEC 02
> **Fecha:** 2026-12-09
> **Objetivo:** Bajar el consumo manteniendo el vídeo en la GPU en preview, cámara, vídeos y navegador.

Spec retroactivo, reconstruido del historial de git. Commits: 08dc7a6, db711ee, 027f062.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- `vendor/gpui-pre-windows` parcheado para pintar texturas NV12 compartidas.
- Cámaras y vídeos decodificados en GPU, con giro de vídeos verticales y aviso si falta el códec.
- `--in-process-gpu` en WebView2 y captura limitada a los fps de la fuente.
- Medidas frente a OBS 33 publicadas en README y web.

**Fuera:**

- Lectura asíncrona de la cámara.

## Modelo de datos

Sin cambios de configuración. Variables `SIGNALFRAME_PREVIEW_CPU` y `SIGNALFRAME_MF_CPU` (entonces `MIDULIVE_*`) fuerzan el camino por CPU.

## Plan de implementación

1. Parchear GPUI y compartir la textura del preview.
2. Dar un gestor DXGI a los lectores de Media Foundation.
3. Optimizar WebView2 y medir.

## Criterios de aceptación

- [x] CPU de la app con cámara: de 25 % a 12 %.
- [x] Vídeo H.264 1080p30: de 69 % a 14 % de CPU.
- [ ] Consumir menos CPU que OBS (medido: 46 % frente a 32 %).

## Decisiones

- **Sí:** mantener un parche propio de GPUI.
- **No:** `--disable-gpu-compositing`, casi duplicaba el coste con vídeo.

## Riesgos

| Riesgo | Mitigación |
| --- | --- |
| Equipos con dos GPU pueden no poder compartir la textura. | Vuelve al camino por CPU. |

## Lo que no está en este spec

- Lectura asíncrona de la cámara.
