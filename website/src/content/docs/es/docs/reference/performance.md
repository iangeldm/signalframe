---
title: Rendimiento
description: Por qué es ligera, la comparación con OBS Studio y cómo se midió.
---

## Comparado con OBS Studio 33

La misma escena en los dos: una pantalla a 1080p, una cámara, un micrófono y un overlay web animado.

|                 | SignalFrame  | OBS Studio 33 | Diferencia |
| --------------- | ------------ | ------------- | ---------- |
| Memoria         | **372 MB**   | 768 MB        | 52 % menos |
| Tiempo de GPU   | **154 ms/s** | 274 ms/s      | 44 % menos |
| Hilos           | **206**      | 232           | 11 % menos |
| CPU (un núcleo) | 46 %         | **32 %**      | 44 % más   |

OBS gana en CPU. Cerca de la mitad de la de SignalFrame es el overlay web: sin él, usa alrededor del 17 %.

### Cómo se midió

- Windows 11, Ryzen 7 7435HS y RTX 4050 Laptop.
- H.264 1080p30 a 10 Mbps CBR con NVENC, grabando en un archivo.
- Media de 60 segundos tras 15 de calentamiento, con todos los procesos de cada app.
- SignalFrame era una versión anterior a la 0.7.0 y se ejecutó sin su ventana. OBS estaba minimizado en la bandeja.

Es una medición en un solo PC. El tuyo dará otros números.

## Por qué es ligera

- El vídeo no sale de la tarjeta gráfica: la captura, la composición, la vista previa y la codificación comparten las mismas texturas.
- Si nada cambia en la escena, no se vuelve a componer.
- Lo que no usas no funciona: el lienzo vertical, quitar el fondo y cada página web solo trabajan mientras hacen falta.
- No hay Electron, ni un Chromium incluido, ni ffmpeg.

Para gastar todavía menos, mira [Gastar menos mientras juegas](/es/docs/gaming/game-mode#gastar-menos-mientras-juegas).
