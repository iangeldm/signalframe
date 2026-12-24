---
title: Cómo funciona por dentro
description: El camino del vídeo y las partes del código.
---

## El camino del vídeo

1. **Captura**: pantallas y ventanas con Windows.Graphics.Capture, cámaras con Media Foundation y sonido con WASAPI.
2. **Composición**: Direct3D 11 une las fuentes y aplica los efectos.
3. **Codificación**: Media Foundation usa el codificador de la tarjeta gráfica (NVIDIA NVENC, Intel Quick Sync o AMD AMF).
4. **Envío**: cada destino lee los mismos paquetes ya codificados y los envía con su propia conexión.

El vídeo no sale de la tarjeta gráfica hasta que está codificado. Por eso añadir un destino no cuesta casi nada.

## Las partes

| Carpeta                                 | Qué tiene                                           |
| --------------------------------------- | --------------------------------------------------- |
| `src/engine`                            | Composición, codificación, audio, envío y grabación |
| `src/twitch`, `src/youtube`, `src/kick` | Cuentas, chat y espectadores de cada plataforma     |
| `src/ui`                                | La interfaz, hecha con [GPUI](https://www.gpui.rs)  |
| `crates/platform`                       | Las llamadas a Windows                              |
| `vendor`                                | GPUI con cambios de rendimiento                     |

## Decisiones

- **Todo el código `unsafe` está en `crates/platform`.** La app lo prohíbe.
- **Cliente RTMP y escritura de MP4 y FLV propios**, sin ffmpeg.
- **Los dos idiomas van juntos en el código**, para que no pueda faltar una traducción.
- **Las claves se cifran con DPAPI**, ligadas a tu usuario de Windows.
- **La app no se actualiza sola**: te avisa y abre la página de descarga.
