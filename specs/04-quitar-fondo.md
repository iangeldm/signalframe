# SPEC 04 — Quitar el fondo de la cámara en la GPU

> **Estado:** Implementado
> **Depende de:** SPEC 01
> **Fecha:** 2026-12-09
> **Objetivo:** Recortar a la persona sin croma usando un modelo en la GPU.

Spec retroactivo, reconstruido del historial de git. Commits: 05be02e.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- Robust Video Matting MobileNetV3 con ONNX Runtime y DirectML, con respaldo en CPU.
- Reducción del frame en GPU y estado recurrente en GPU (`IoBinding`).
- Modos equilibrado (768 px) y rápido (512 px).
- `scripts/convert-rvm.py` para preparar el modelo.

**Fuera:**

- Desenfocar o sustituir el fondo.

## Modelo de datos

Modelo en `resources/models/rvm_mobilenetv3_r050.onnx`, incrustado en el ejecutable.

## Plan de implementación

1. Convertir el modelo a formas fijas.
2. Sustituir el stub de segmentación.
3. Actualizar licencias.

## Criterios de aceptación

- [x] `--selftest --camera --remove-bg` saca a la persona sin fondo.
- [ ] La CPU sube menos de 5 puntos a 1080p30 (medido: unos +10).

## Decisiones

- **Sí:** formas fijas; con dinámicas DirectML iba unas 3 veces más lento.
- **Sí:** RVM (GPL-3.0), compatible con la licencia del proyecto.

## Riesgos

| Riesgo | Mitigación |
| --- | --- |
| El coste de CPU por frame sigue alto. | Pendiente en el roadmap de rendimiento. |

## Lo que no está en este spec

- Desenfocar o sustituir el fondo.
