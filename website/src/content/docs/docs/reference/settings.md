---
title: Settings
description: What is in each section of Settings and what the main values mean.
---

They open with `Ctrl+,`. If you don't know where something is, type it in **Search settings**: it shows matches from every section, ready to change.

## Sections

| Section           | What it has                                              |
| ----------------- | -------------------------------------------------------- |
| Stream            | Platforms, keys and accounts                             |
| Output            | Encoder, bitrate and audio quality                       |
| Video             | Resolution, frame rate and vertical canvas               |
| Audio             | Microphone, computer sound and ducking                   |
| Recording         | Folder, quality and codec                                |
| General           | Language, updates, backups, OBS and moving to another PC |
| Scenes and game   | Game mode, automatic scenes and break                    |
| Hotkeys and mouse | Global hotkeys and mouse buttons                         |

## Initial values

| Setting                          | Value                      |
| -------------------------------- | -------------------------- |
| Resolution and fps               | 1920×1080 at 30 fps        |
| Encoder                          | H.264 on the graphics card |
| Video bitrate                    | 6000 kbps, CBR             |
| Audio bitrate                    | 160 kbps, AAC              |
| Keyframe interval                | 2 seconds                  |
| H.264 profile                    | High                       |
| Recording                        | High quality, HEVC         |
| Reconnection and dynamic bitrate | On                         |

Rate control, profile and keyframe interval are in **Output → Advanced**. Platforms ask for CBR and 2 seconds: change them only if you know why.

## Which bitrate to use

The limit is set by your upload and by [each platform](/docs/streaming/destinations#limits). For 1080p at 30 fps, 6000 kbps is a good start. For 60 fps or games with a lot of movement, raise it if your platform and your connection allow it.

## Language

The app is in English and Spanish. By default it follows Windows, and you can change it in **General**.
