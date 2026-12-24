---
title: Destinations
description: Where to find the key of each platform, its limits and how multistreaming works.
---

A destination is a platform you stream to. You can have several on at the same time: SignalFrame sends the video from your PC straight to each one, without a server in between.

## Where to find each key

| Platform  | Where                                                                                                         | Keep in mind                                                                   |
| --------- | ------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| YouTube   | **Connect to YouTube**, or YouTube Studio → Go live                                                           | Supports HEVC                                                                  |
| Twitch    | **Connect to Twitch**, or Creator Dashboard → Settings → Stream                                               | Optional [Enhanced Broadcasting](/docs/streaming/twitch#enhanced-broadcasting) |
| Kick      | Dashboard → Settings → Stream URL & Key                                                                       | Use the server URL Kick gives you                                              |
| Instagram | instagram.com → Create → Live video                                                                           | Vertical                                                                       |
| TikTok    | LIVE Studio or LIVE Producer                                                                                  | Your account needs RTMP access. Paste the server URL too                       |
| X         | Media Studio → Producer → Sources                                                                             | Requires Premium                                                               |
| Facebook  | [Live Producer](https://www.facebook.com/live/producer) → Streaming software                                  |                                                                                |
| LinkedIn  | [Events Admin](https://www.linkedin.com/events-admin/?ownerType=member) → your event → Media Studio → Get key | Needs LinkedIn Live access. The URL and key change with each event             |

For any other service, use **Add custom RTMP** with its server and its key.

## Turning them on and off

The switches in **Destinations** also work during the stream. Turning one on joins it right away. Turning one off asks first, and the rest keep going.

## One encode for all of them

All the destinations on a canvas receive the same video. Adding one costs you upload, not more work for the graphics card. The exception is Twitch with Enhanced Broadcasting, which has its own encode.

For that reason, the bitrate of a canvas drops to the lowest limit among the destinations that are on. With LinkedIn on, for example, the whole horizontal canvas goes out at 6000 kbps at most.

## Limits

The maximum video bitrate SignalFrame uses for each platform:

| Platform                       | Maximum     |
| ------------------------------ | ----------- |
| YouTube                        | 51,000 kbps |
| X                              | 12,000 kbps |
| Facebook                       | 9000 kbps   |
| Twitch                         | 8500 kbps   |
| Kick                           | 8000 kbps   |
| Instagram, TikTok and LinkedIn | 6000 kbps   |

LinkedIn also asks for 16:9, up to 1080p and 30 fps.

## How much upload you need

Add up the bitrate of each destination that is on. Three platforms at 6000 kbps are 18 Mbps, plus the audio. Leave some margin: if your upload can't keep up, [the bitrate drops by itself](/docs/streaming/staying-live#adaptive-bitrate).

## LinkedIn, step by step

1. Start streaming in SignalFrame. LinkedIn shows a private preview and nobody sees you yet.
2. Click **Go live** in Media Studio.
3. To finish, click **End live** there first and then stop streaming in SignalFrame.
