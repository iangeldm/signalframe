---
title: How it works inside
description: The path of the video and the parts of the code.
---

## The path of the video

1. **Capture**: screens and windows with Windows.Graphics.Capture, cameras with Media Foundation and sound with WASAPI.
2. **Composition**: Direct3D 11 joins the sources and applies the effects.
3. **Encoding**: Media Foundation uses the encoder of the graphics card (NVIDIA NVENC, Intel Quick Sync or AMD AMF).
4. **Sending**: each destination reads the same encoded packets and sends them with its own connection.

The video stays on the graphics card until it is encoded. That's why adding a destination costs almost nothing.

## The parts

| Folder                                  | What it has                                          |
| --------------------------------------- | ---------------------------------------------------- |
| `src/engine`                            | Composition, encoding, audio, sending and recording  |
| `src/twitch`, `src/youtube`, `src/kick` | Accounts, chat and viewers of each platform          |
| `src/ui`                                | The interface, made with [GPUI](https://www.gpui.rs) |
| `crates/platform`                       | The calls to Windows                                 |
| `vendor`                                | GPUI with performance changes                        |

## Decisions

- **All the `unsafe` code is in `crates/platform`.** The app forbids it.
- **Own RTMP client and MP4 and FLV writers**, without ffmpeg.
- **Both languages go together in the code**, so a translation can't be missing.
- **Keys are encrypted with DPAPI**, tied to your Windows user.
- **The app doesn't update itself**: it tells you and opens the download page.
