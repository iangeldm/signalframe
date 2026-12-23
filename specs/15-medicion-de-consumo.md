# SPEC 15 — Medición de consumo

> **Estado:** Implementado
> **Depende de:** SPEC 14
> **Fecha:** 2026-12-23
> **Objetivo:** Comparar el consumo de dos versiones con la misma escena y sin medir a ojo.

## Alcance

**Dentro:**

- `scripts/bench.ps1`: CPU, memoria privada, GPU, hilos y procesos de todo el árbol de la app, WebView2 incluido.
- Dos fases, en reposo y grabando, en alrededor de un minuto.
- Escena fija a 1080p60: colores, texto y un overlay web animado.
- Línea base en `target/bench-baseline.json` con `-Save`; las demás ejecuciones muestran la diferencia.

**Fuera:**

- Cámara, micrófono y captura de pantalla: dependen de lo que haya conectado y a la vista.
- Fallar en la CI por una regresión: los runners no tienen GPU.

## Decisiones

- **Perfil temporal.** El script usa `SIGNALFRAME_CONFIG_DIR` y lo borra al acabar: no toca el perfil real.
- **Clases CIM en vez de contadores con nombre.** Los nombres de los contadores cambian con el idioma de Windows.
- **La línea base no va en git.** Sólo sirve en el equipo en que se midió.
- **No mide con otra copia abierta.** Falsearía el resultado.

## Criterios de aceptación

- [x] Mide las dos fases y cierra sólo los procesos que ha abierto.
- [x] Compara con la línea base si existe.
