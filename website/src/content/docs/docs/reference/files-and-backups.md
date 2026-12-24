---
title: Files and backups
description: Where your settings are, how to back them up and how to move to another PC.
---

## Where everything is

| What                      | Where                                                                 |
| ------------------------- | --------------------------------------------------------------------- |
| Settings, scenes and keys | `%APPDATA%\SignalFrame\config.json`                                   |
| Log                       | `%LOCALAPPDATA%\SignalFrame\Logs\signalframe.log`                     |
| Recordings and replays    | Your Videos folder, or the one you choose in **Settings → Recording** |

To open one of these folders, paste its path in File Explorer.

## Your keys

Stream keys and sessions are encrypted with your Windows user. Copying `config.json` to another PC doesn't bring the keys: for that, export a package.

## Back up

**Settings → General → Save a copy…** saves the settings wherever you want and **Restore…** recovers them. The keys are still tied to your Windows user. Before restoring or importing, SignalFrame saves what you had next to `config.json`.

## Move to another PC

1. On the old PC, **Settings → General → Export…** creates a `.sfpack` file.
2. Copy it to the new one.
3. There, **Import…** shows what it contains before applying it.
4. Review the list at the end: cameras, microphones and screens depend on each PC.

It takes your settings, scenes, hotkeys, filters, images, videos, sounds and local web pages.

:::danger[With or without a password]

- **With a password**, it also takes the stream keys and the Twitch and YouTube sessions, and all the settings are encrypted.
- **Without one**, no keys go in, but the addresses of the browser sources can be read. Some alert services put a private token in them. Don't share that file.
  :::
