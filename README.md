<p align="center">
  <img src="docs/icon.png" width="128" height="128" alt="SignalFrame icon">
</p>

<h1 align="center">SignalFrame</h1>

<p align="center">
  <b>Go live everywhere at once. Native on Windows, light on your PC.</b><br>
  A native alternative to OBS, written in Rust.
</p>

<p align="center">
  <a href="https://github.com/iangelmanuel/signalframe/releases/latest"><b>Download for Windows</b></a>
  &nbsp;·&nbsp;
  <a href="docs/GUIDE.md">Guide</a>
  &nbsp;·&nbsp;
  <a href="docs/DEVELOPMENT.md">Build from source</a>
</p>

<p align="center">
  <img src="docs/screenshot.png" alt="SignalFrame with a horizontal and a vertical canvas, ready to stream to YouTube, Twitch, Kick and TikTok">
</p>

## Features

- **Multistream** to YouTube, Twitch, Kick, Instagram, TikTok, X, Facebook, LinkedIn or any RTMP server. Encoded once, sent everywhere; a dropped destination reconnects on its own.
- **Horizontal and vertical at the same time**: a second 9:16 canvas with its own layout for TikTok, Instagram and YouTube Shorts.
- **Twitch and YouTube built in**: sign in and the stream key sets itself. Stream title and category without leaving the app, Twitch Enhanced Broadcasting.
- **One chat for Twitch, YouTube and Kick** (Kick is read-only): filters and search, viewers per platform, a separate window for your second monitor, and any message on stream with one click.
- **Made for playing**: game mode, global hotkeys with push to talk, automatic scenes per app, one-press break, instant replay from 5 seconds to 15 minutes and a soundboard on your keys.
- **Audio**: a filter chain per input (noise suppression, gate, EQ, compressor…) that you can hear while you adjust it, per-app audio and ducking.
- **Sources**: screen, window, camera, mic, images, video, text, countdowns, web pages and on-screen chat.
- **Camera background removal** without a green screen, on the GPU (Robust Video Matting with DirectML).
- **Recording** to MP4 straight from the stream, no second encode. Pause and resume into the same file, which stays playable even if your PC loses power.
- **Take it to another PC**: one file with your scenes, settings, images and sounds, and your keys too if you set a password.
- **Built for long streams**: adaptive bitrate when your upload struggles, and cameras, mics and captures that recover by themselves.
- **Tells you when there's a new version**: an **Update** button shows up in the title bar and opens the download page, and the next time you open the app it shows what changed.
- In **English and Spanish**.

## Light by design

SignalFrame vs OBS Studio 33 on Windows, with the same scene (1080p screen, 4K camera at 1080p30, microphone and an animated web overlay):

|                    | SignalFrame     | OBS Studio 33 | SignalFrame uses |
| ------------------ | ------------ | ------------- | ------------- |
| CPU (one core)     | 46 %         | **32 %**      | 44 % more     |
| Memory             | **372 MB**   | 768 MB        | 52 % less     |
| GPU time           | **154 ms/s** | 274 ms/s      | 44 % less     |
| Threads            | **206**      | 232           | 11 % less     |

<sub>Measured on Windows 11 (Ryzen 7 7435HS, RTX 4050 Laptop). H.264 1080p30 at 10 Mbps CBR with NVENC, recording to a file; average of 60 s after 15 s of warm-up, every process of each app included (WebView2 for SignalFrame, CEF for OBS). SignalFrame ran without its window (`--selftest`) and OBS minimized to the tray. About half of SignalFrame's CPU is the WebView2 overlay; without it, SignalFrame uses ~17 %.</sub>

Video stays on the GPU: capture (Windows.Graphics.Capture), compositing (Direct3D 11) and hardware encoding (Media Foundation: NVIDIA NVENC, Intel Quick Sync, AMD AMF) share the same GPU textures. When nothing on screen changes, nothing is redrawn. No Electron, no bundled Chromium, no ffmpeg.

## Install

1. Download the latest `SignalFrame-…-windows-x64.zip` from [Releases](https://github.com/iangelmanuel/signalframe/releases/latest).
2. Unzip it anywhere and open **SignalFrame.exe**.
3. Add your stream keys in **Settings → Stream** (`Ctrl+,`) and hold **Start Streaming**.

Requires Windows 10 (version 2004) or Windows 11, 64-bit, and a Direct3D 11 GPU. Browser sources use the Microsoft Edge WebView2 Runtime (included in Windows 11).

## Build from source

```sh
git clone https://github.com/iangelmanuel/signalframe && cd signalframe
cargo run --release
```

Signing in to Twitch or YouTube needs your own app credentials in `.env.local`: see [Development](docs/DEVELOPMENT.md#platform-credentials).

## Thanks

To [OBS Studio](https://obsproject.com) and everyone who has built it over the years. For more than a decade they have made live streaming free and open for everyone, and their work is the bar every streaming app is measured against. SignalFrame is an independent project that shares no code with OBS Studio, but it owes a lot to the path they opened. Thank you.

## License

SignalFrame is a modified version (fork) of [Midulive](https://github.com/midudev/midulive) by midudev. It is free software under the [GNU GPL v3](LICENSE) with the original [additional terms](NOTICE.md):

> Based on Midulive by midudev (https://github.com/midudev/midulive)

- **Credit**: the notice above appears in the About window, and the source files keep the original copyright.
- **Name and icon**: SignalFrame is not Midulive, is not official and is not endorsed by its author. It does not use the Midulive name or icon. See [TRADEMARKS.md](TRADEMARKS.md).

Third-party notices are in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). Platform logos are trademarks of their owners.
