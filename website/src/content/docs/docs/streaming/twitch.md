---
title: Twitch
description: Sign in, Enhanced Broadcasting, test mode and moderation on Twitch.
---

## Connect your account

In **Settings → Stream → Twitch**, press **Connect to Twitch**. The browser opens to authorize SignalFrame: you never type your password in the app.

With the account connected:

- the stream key fills in by itself,
- the title, category, tags and language are changed from the side panel,
- the [chat](/docs/chat/chat-panel) lets you write and moderate.

If your build has no Client ID, it asks for one. Register an app at [dev.twitch.tv/console](https://dev.twitch.tv/console) with the client type **Public** and paste its Client ID there.

You can also use Twitch without connecting: paste the key to stream, or type a channel name to read its chat.

## Enhanced Broadcasting

Twitch decides which qualities it wants from your PC, and SignalFrame encodes them all on the graphics card and sends them over one connection. This way your viewers can choose quality. Twitch supports it on NVIDIA cards.

With **Dual Format** it also sends the [vertical canvas](/docs/streaming/vertical-canvas).

## Test mode

Twitch receives the stream, including Enhanced Broadcasting, but doesn't publish it or notify your followers. See the result with the **View the test in Twitch Inspector** link.

## Moderate

- Commands such as `/ban`, `/slow` or `/raid` autocomplete as you type.
- Right-click a message to delete it or time its author out for 10 minutes.

## Markers

A [global hotkey](/docs/gaming/hotkeys) leaves a marker on the stream, so you can find the moment later in the video.

## Alerts

The **Twitch alerts** source shows subscriptions and gifts, only on what Twitch receives.
