---
title: Import from OBS
description: Bring your OBS Studio profile and scenes to SignalFrame.
---

## From the app

Open **Settings → General → Import from OBS**. Your current settings are backed up first.

## What it brings

It reads the **active** profile and scene collection of OBS:

- canvas, encoder, bitrates and recordings folder,
- the streaming service and the Aitum Multistream outputs,
- the microphone,
- the scenes and sources of the main canvas.

When it finishes, a report lists anything that has no equivalent. Review it before going live: plugins and their effects are the usual ones.

## From the command line

With SignalFrame closed:

```powershell
.\SignalFrame.exe --import-obs --dry-run
.\SignalFrame.exe --import-obs
```

The first one only shows what it would do. To read another OBS installation, add `--obs-dir <folder>`.

## Differences you will notice

| In OBS                       | In SignalFrame                                              |
| ---------------------------- | ----------------------------------------------------------- |
| Multistreaming with a plugin | [Destinations](/docs/streaming/destinations), included      |
| Replay buffer                | [Instant replay](/docs/gaming/instant-replay)               |
| Automatic scene switcher     | [Automatic scenes](/docs/gaming/game-mode#automatic-scenes) |
| Video capture device         | **Video device**                                            |
| Application audio capture    | **+** in the [mixer](/docs/audio/mixer)                     |

SignalFrame doesn't load OBS plugins.
