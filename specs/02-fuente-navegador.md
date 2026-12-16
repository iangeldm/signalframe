# SPEC 02 — Fuente de navegador con audio

> **Estado:** Implementado
> **Depende de:** SPEC 01
> **Fecha:** 2026-12-09
> **Objetivo:** Mostrar páginas web con transparencia como fuente y meter su sonido en la mezcla.

Spec retroactivo, reconstruido del historial de git. Commits: be45508, fa7f5f1.
Un criterio marcado significa que consta como comprobado en el historial; no se ha vuelto a verificar al escribir este documento.

## Alcance

**Dentro:**

- WebView2 con controlador de composición capturado con Windows.Graphics.Capture, con alfa.
- Audio del árbol de procesos del navegador como una entrada del mezclador.
- Interruptor «Silenciar audio» por fuente, sin recargar la página.

**Fuera:**

- Volumen por página (todas comparten proceso y una sola entrada).

## Modelo de datos

`BrowserSource::muted`, que no forma parte de la clave de captura.

## Plan de implementación

1. Capturar la página con WebView2.
2. Capturar su audio con WASAPI process loopback en modo INCLUDE y mezclarlo.

## Criterios de aceptación

- [x] Una página con un tono de 1 kHz aparece en el MP4 de `--selftest --browser` (-13,6 dB RMS).
- [ ] Una alerta real de un servicio externo se oye en una grabación.

## Decisiones

- **Sí:** una sola entrada de audio para todas las páginas.
- **No:** CEF; WebView2 ya viene con Windows 11.

## Riesgos

| Riesgo | Mitigación |
| --- | --- |
| En Windows 10 puede faltar el WebView2 Runtime. | Documentado como requisito. |

## Lo que no está en este spec

- Volumen por página (todas comparten proceso y una sola entrada).
