---
title: Performance
description: Why it is light, the comparison with OBS Studio and how it was measured.
---

## Compared with OBS Studio 33

The same scene in both: a 1080p screen, a camera, a microphone and an animated web overlay.

|                | SignalFrame  | OBS Studio 33 | Difference |
| -------------- | ------------ | ------------- | ---------- |
| Memory         | **372 MB**   | 768 MB        | 52% less   |
| GPU time       | **154 ms/s** | 274 ms/s      | 44% less   |
| Threads        | **206**      | 232           | 11% less   |
| CPU (one core) | 46%          | **32%**       | 44% more   |

OBS wins on CPU. About half of SignalFrame's is the web overlay: without it, it uses about 17%.

### How it was measured

- Windows 11, Ryzen 7 7435HS and RTX 4050 Laptop.
- H.264 1080p30 at 10 Mbps CBR with NVENC, recording to a file.
- Average of 60 seconds after 15 of warm-up, with every process of each app.
- SignalFrame was a version before 0.7.0 and ran without its window. OBS was minimized to the tray.

It is one measurement on one PC. Yours will give other numbers.

## Why it is light

- The video doesn't leave the graphics card: capture, composition, preview and encoding share the same textures.
- If nothing changes in the scene, it isn't composed again.
- What you don't use doesn't run: the vertical canvas, background removal and each web page only work while they are needed.
- There is no Electron, no bundled Chromium and no ffmpeg.

To use even less, see [Use less while you play](/docs/gaming/game-mode#use-less-while-you-play).
