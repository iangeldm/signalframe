<div align="center">

<img src="docs/icon.png" width="112" height="112" alt="SignalFrame logo">

# SignalFrame

### Go live everywhere at once. Native on Windows, light on your PC

[![CI](https://github.com/iangeldm/signalframe/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/iangeldm/signalframe/actions/workflows/ci.yml)
[![Version](https://img.shields.io/github/v/release/iangeldm/signalframe?label=version&color=10B981)](https://github.com/iangeldm/signalframe/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Windows-64748B)](#downloads)
[![License](https://img.shields.io/badge/license-GPL--3.0-000000)](LICENSE)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-iangeldm-FFDD00?logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/iangeldm)

[**Download**](#downloads) &nbsp;•&nbsp;
[**Website**](https://signal-frame-live.vercel.app) &nbsp;•&nbsp;
[**Guide**](docs/GUIDE.md) &nbsp;•&nbsp;
[**Performance**](#performance) &nbsp;•&nbsp;
[**Changelog**](CHANGELOG.md) &nbsp;•&nbsp;
[**Contributing**](CONTRIBUTING.md) &nbsp;•&nbsp;
[**Support**](#support-the-project)

[<img src="website/docs/img/preview.webp" width="880" alt="The SignalFrame website: the headline One signal, every screen next to the logo made of red and white 3D pixels">](https://signal-frame-live.vercel.app)

</div>

---

## What it is

A native alternative to OBS for Windows, written in Rust: it streams to several
platforms at once and records, with a horizontal and a vertical canvas.

<img src="docs/screenshot.png" width="880" alt="SignalFrame with a horizontal and a vertical canvas, ready to stream to YouTube, Twitch, Kick and TikTok">

> **SignalFrame is a fork of [Midulive](https://github.com/midudev/midulive), created by [Miguel Ángel Durán (midudev)](https://github.com/midudev).** Midulive is the original app and the base of this one: thank you for making it free software. SignalFrame continues as an independent project for Windows. It is not Midulive, nor official or endorsed by its author. [Full credits](#credits).

## Downloads

[![Download the latest version](https://img.shields.io/badge/Download-latest_version-10B981?style=for-the-badge)](https://github.com/iangeldm/signalframe/releases/latest)

| System | File |
| ------ | ---- |
| Windows 10 (2004) and 11, 64-bit | [`SignalFrame-0.8.1-windows-x64.zip`](https://github.com/iangeldm/signalframe/releases/download/v0.8.1/SignalFrame-0.8.1-windows-x64.zip) · [SHA-256](https://github.com/iangeldm/signalframe/releases/download/v0.8.1/SignalFrame-0.8.1-windows-x64.zip.sha256) |

The link is for `v0.8.1`. [All the versions](https://github.com/iangeldm/signalframe/releases). The build isn't signed
yet: if SmartScreen warns, click **More info → Run anyway**.

## Features

- **Multistream** to YouTube, Twitch, Kick, Instagram, TikTok, X, Facebook, LinkedIn or any RTMP server. Encoded once, sent everywhere; a dropped destination reconnects on its own.
- **Horizontal and vertical at the same time**: a second 9:16 canvas with its own layout for TikTok, Instagram and YouTube Shorts.
- **Twitch and YouTube built in**: sign in and the stream key sets itself. Stream title and category without leaving the app, Twitch Enhanced Broadcasting. YouTube sign-in needs [your own Google credentials](docs/DEVELOPMENT.md#platform-credentials) for now; a pasted stream key always works.
- **One chat for Twitch, YouTube and Kick** (Kick is read-only): filters and search, viewers per platform, a separate window for your second monitor, and any message on stream with one click.
- **Made for playing**: game mode, global hotkeys with push to talk, automatic scenes per app, one-press break, and instant replay from 5 seconds to 15 minutes.
- **Soundboard, hotkeys and mouse buttons** that work with a game in front.
- **Audio**: a filter chain per input (noise suppression, gate, EQ, compressor…) that you can hear while you adjust it, per-app audio and ducking.
- **Sources**: screen, window, camera, mic, images, video, text, countdowns, web pages and on-screen chat. Swap the screen, window, camera or file of a source in its properties, keeping its place and effects.
- **Camera background removal** without a green screen, on the GPU (Robust Video Matting with DirectML).
- **Recording** to MP4 with its own high-quality encoder, or straight from the stream with no second encode. Pause and resume into the same file, which stays playable even if your PC loses power.
- **Take it to another PC**: one file with your scenes, settings, images and sounds, and your keys too if you set a password.
- **Built for long streams**: adaptive bitrate when your upload struggles, and cameras, mics and captures that recover by themselves.
- **Tells you when there's a new version**: an **Update** button shows up in the title bar and opens the download page, and the next time you open the app it shows what changed.
- In **English and Spanish**.

## Performance

### Compared with OBS Studio

SignalFrame and OBS Studio 33 on Windows, with the same scene (1080p screen, 4K camera at 1080p30, microphone and an animated web overlay):

|                    | SignalFrame     | OBS Studio 33 | SignalFrame uses |
| ------------------ | ------------ | ------------- | ------------- |
| CPU (one core)     | 46 %         | **32 %**      | 44 % more     |
| Memory             | **372 MB**   | 768 MB        | 52 % less     |
| GPU time           | **154 ms/s** | 274 ms/s      | 44 % less     |
| Threads            | **206**      | 232           | 11 % less     |

<sub>Measured with a version before 0.7.0, on Windows 11 (Ryzen 7 7435HS, RTX 4050 Laptop). H.264 1080p30 at 10 Mbps CBR with NVENC, recording to a file; average of 60 s after 15 s of warm-up, every process of each app included (WebView2 for SignalFrame, CEF for OBS). SignalFrame ran without its window (`--selftest`) and OBS minimized to the tray. About half of SignalFrame's CPU is the WebView2 overlay; without it, SignalFrame uses ~17 %.</sub>

## Stack

[Rust](https://www.rust-lang.org/) with [GPUI](https://www.gpui.rs) for the
interface. Video stays on the GPU: capture (Windows.Graphics.Capture), compositing (Direct3D 11) and hardware encoding (Media Foundation: NVIDIA NVENC, Intel Quick Sync, AMD AMF) share the same GPU textures. When nothing on screen changes, nothing is redrawn. No Electron, no bundled Chromium, no ffmpeg.

## Getting started

### Use the app

1. [Download the zip](#downloads).
2. Unzip it anywhere and open **SignalFrame.exe**.
3. Add your stream keys in **Settings → Stream** (`Ctrl+,`) and hold **Start Streaming**.

Requires Windows 10 (version 2004) or Windows 11, 64-bit, and a Direct3D 11 GPU. Browser sources use the Microsoft Edge WebView2 Runtime (included in Windows 11).

### Build from source

```sh
git clone https://github.com/iangeldm/signalframe && cd signalframe
cargo run --release
```

Signing in to Twitch or YouTube needs your own app credentials in `.env.local`: see [Development](docs/DEVELOPMENT.md#platform-credentials).

## Documentation

| Document | What it covers |
| --- | --- |
| [Guide](docs/GUIDE.md) | Using the app: destinations, chat, audio, scenes, recording |
| [Manual](https://signal-frame-live.vercel.app/docs) | The same and more, page by page |
| [Update notes](https://signal-frame-live.vercel.app/blog) | What changed in each version, explained |
| [Development](docs/DEVELOPMENT.md) | Building, testing, architecture and credentials |
| [Versioning and releases](docs/VERSIONING.md) | Version numbers and how a release is published |
| [Design system](DESIGN.md) | Colors, components and layout (in Spanish) |
| [Roadmap](docs/ROADMAP.md) and [specs](docs/ROADMAP-SPECS.md) | What is done and what is next (in Spanish) |
| [Security](SECURITY.md) | Reporting a vulnerability |
| [Contributing](CONTRIBUTING.md) | How to contribute: bugs, branches, commits and PRs |
| [Changelog](CHANGELOG.md) | History of changes |

## Support the project

If SignalFrame helps you in your streams, you can buy me a coffee or give the repo
a star ⭐.

[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support%20SignalFrame-FFDD00?style=for-the-badge&logo=buy-me-a-coffee&logoColor=black)](https://buymeacoffee.com/iangeldm)

## Credits

**[Midulive](https://github.com/midudev/midulive)**, by **[Miguel Ángel Durán (midudev)](https://github.com/midudev)** and its contributors, is the project SignalFrame starts from. The original streaming engine, interface, multistreaming, vertical canvas and Twitch and YouTube integrations come from there, first written for macOS. Its full commit history is kept in this repository.

SignalFrame adds the Windows version (Direct3D 11, Media Foundation, WASAPI and WebView2), its own name, logo and interface design, and features such as the audio filters, soundboard, Kick chat, chat window, instant replay, hotkeys and `.sfpack` packages. If you use a Mac, go to [Midulive](https://github.com/midudev/midulive).

Thanks also to:

- [OBS Studio](https://obsproject.com) and everyone who has built it. For more than a decade they have made live streaming free and open, and their work is the bar every streaming app is measured against. SignalFrame shares no code with it.
- [GPUI](https://www.gpui.rs), the interface framework by Zed Industries, and every library in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## License

Free software under the [GNU GPL v3](LICENSE), with the [additional terms](NOTICE.md) of the original project:

> Based on Midulive by midudev (https://github.com/midudev/midulive)

- **Credit**: the notice above also appears in the About window, and the source files keep the original copyright. Keep both if you build on SignalFrame.
- **Name and icon**: SignalFrame does not use the Midulive name or icon. See [TRADEMARKS.md](TRADEMARKS.md).

Platform logos are trademarks of their owners.

## Author

**Angel De La Torre**

- GitHub: [@iangeldm](https://github.com/iangeldm)
- LinkedIn: [@iangeldm](https://www.linkedin.com/in/iangeldm)
- X: [@iangeldm](https://x.com/iangeldm)
- Website: [angeldm.dev](https://angeldm.dev)

---

<div align="center">

If anything in this repo helped you, leave a star ⭐

A project by [Angel DM](https://angeldm.dev)

<a href="https://verlun.com">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/verlun-signature-dark.svg">
    <img src="docs/img/verlun-signature-light.svg" width="136" height="48" alt="Developed by Verlun">
  </picture>
</a>

</div>
