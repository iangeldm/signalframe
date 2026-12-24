---
title: Your first stream
description: From opening the app to being live, step by step.
---

## 1. Add a destination

Open **Settings → Stream** with `Ctrl+,`, paste the stream key of your platform and turn it on. For Twitch and YouTube, **Connect** fills in the key for you.

Where each key is: [Destinations](/docs/streaming/destinations).

:::danger[Your key is like a password]
Anyone who has it can stream on your channel. Don't show it on screen or send it to anyone.
:::

## 2. Build the scene

1. Press **+** in the **Sources** panel and choose a screen, a window or your camera.
2. Drag it in the preview to place it, and pull a corner to resize it. It snaps to the edges and the center.
3. Add the rest: an image, a text, the chat.

More in [Sources](/docs/scenes/sources).

## 3. Check the sound

Talk and look at the microphone in the mixer: its bar has to move. If your voice sounds noisy or quiet, start from a [filter preset](/docs/audio/filters#presets).

## 4. Try it without an audience

- **Recording** a minute with `Ctrl+Shift+R` is the quickest way to see and hear the result.
- On Twitch, **Test mode** sends the stream without publishing it or notifying anyone.

## 5. Go live

Hold **Start streaming** until it fills up, or press `Ctrl+Shift+S`. Before starting, SignalFrame warns you about a silent mic, a black source or a destination without a key.

To stop, do the same again. It is a held button so that a stray click doesn't cut your stream.

## A good starting point

SignalFrame starts at 1920×1080, 30 fps and 6000 kbps, with the encoder of your graphics card. It suits most connections. Before raising the bitrate, check the upload speed of your connection and the [limit of each platform](/docs/streaming/destinations#limits).
