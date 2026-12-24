---
title: Staying live
description: What SignalFrame does when the network, a device or the graphics card fails.
---

## Before starting

SignalFrame checks the scene and warns you about a muted or silent mic, a black source or a destination without a key.

## Adaptive bitrate

If your upload can't keep up, the bitrate drops until the network recovers and then climbs back. When only one destination is slow, that one drops frames and the others don't notice.

You can turn it off with **Dynamic bitrate**, in [Settings](/docs/reference/settings).

## Reconnection

A destination that drops retries after 1, 2, 4 and 8 seconds, and then every 10. The rest keep streaming.

## Devices and graphics card

Cameras, microphones and captures reopen by themselves if Windows stops them or you unplug them. If the encoder session is lost, it is created again without cutting the stream.

## If the picture and the sound drift apart

**Controls → Resync audio and video** empties the send queues and starts again from a full frame.

## The status bar

It shows the use of the graphics card and whether composing and encoding really run on it. Click it to see the details and one-click fixes.
