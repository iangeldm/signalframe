---
title: YouTube
description: Stream to YouTube with a key or with your account, in horizontal and vertical.
---

## With a stream key

It always works and needs nothing else. Copy the key from YouTube Studio → **Go live** and paste it in **Settings → Stream → YouTube**.

## With your account

**Connect to YouTube** fills in the server and the key, and adds the live chat to the side panel.

:::caution[It needs your own Google credentials for now]
The published version has none of its own yet. If you don't want to set this up, use the stream key.
:::

1. In [Google Cloud Console](https://console.cloud.google.com/apis/credentials), create an OAuth client of type **Desktop app**.
2. Enable **YouTube Data API v3**.
3. Add your account as a test user.
4. Paste the client ID and its secret in **Settings → Stream → YouTube**.

The chat is read through that API, which has a daily quota. SignalFrame asks every 4 seconds when there is activity, and up to every 12 when it is quiet.

## Horizontal and vertical at once

**Settings → Stream → Add YouTube vertical** creates a second output with its own key. There are two ways to use it:

- **As a separate stream.** YouTube shows it in the Shorts feed.
- **As part of the same one.** In the vertical preview of YouTube Studio, choose **Encoder** and that second key. When both signals arrive, click **Go live**.

The chat of both appears in the same panel, your messages go to both and the viewers add up.
