---
title: Troubleshooting
description: The most common problems and how to solve them.
---

## Windows doesn't let me open the app

It is the SmartScreen warning, because the app isn't signed yet. Click **More info** and then **Run anyway**.

## The camera or the mic doesn't show up

1. In Windows, open **Settings → Privacy & security → Camera** (or **Microphone**) and turn on access for desktop apps.
2. Close other programs that are using the camera.
3. If it still fails, unplug it and plug it back in: SignalFrame opens it again by itself.

## My hotkeys don't work in a game

The game is probably running as administrator. Open SignalFrame as administrator too.

## A destination doesn't connect

- Copy the key again: some platforms change it with each stream.
- For Kick, TikTok and LinkedIn, check the server URL too.
- Make sure your account has permission: TikTok, X and LinkedIn ask for it.

## The quality drops during the stream

Your upload can't keep up and the [adaptive bitrate](/docs/streaming/staying-live#adaptive-bitrate) is protecting the stream. Lower the bitrate, turn off a destination or use a cable instead of Wi-Fi.

If it is always low, check which destinations are on: [the one with the lowest limit](/docs/streaming/destinations#one-encode-for-all-of-them) sets the maximum for the rest.

## I hear Discord or the music twice

The app has its own channel and also plays in **System audio**. Mute that one.

## The voice and the picture don't match

Use **Controls → Resync audio and video**. If it always happens with the same camera, add a [delay](/docs/audio/filters#common-problems) to the mic.

## A web source doesn't show up

On Windows 10, install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Windows 11 already includes it.

## The YouTube chat stops

The API has a daily quota for each set of credentials. It is renewed the next day; the stream isn't affected.

## Nothing here helps

Open an [issue](https://github.com/iangeldm/signalframe/issues) with your version (it's in the About window), your graphics card, what you did and what happened. The [log](/docs/reference/files-and-backups) helps a lot, but read it before attaching it.

:::danger
Never paste your stream keys. To report a security problem, use the [private form](https://github.com/iangeldm/signalframe/security), not an issue.
:::
