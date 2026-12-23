# SignalFrame guide

## Getting started

1. Open **Settings → Stream** (`Ctrl+,`), paste the stream key of each platform and turn it on. For Twitch and YouTube, **Connect** fills it in for you.
2. Add sources with **+** in the Sources panel. Drag them in the preview to move and resize (they snap to edges and center; hold `Shift` to resize freely).
3. Hold **Start Streaming** until it fills up (or press `Ctrl+Shift+S`). Stopping works the same way.

Windows needs camera and microphone access turned on for desktop apps (**Settings → Privacy & security → Camera / Microphone**). Screen capture needs no permission.

At 50 or 60 fps, **Eco preview** limits the preview to 30 fps while streaming and recording at the configured rate. Click the fps indicator in the status bar to turn it off for a full-rate preview.

## Shortcuts

| Keys | Action |
| --- | --- |
| `Ctrl+Shift+S` | Start / stop streaming |
| `Ctrl+Shift+R` | Start / stop recording |
| `Ctrl+1` … `Ctrl+9` | Switch scene |
| `Ctrl+,` | Settings |
| `Ctrl+Z` / `Ctrl+Shift+Z` (or `Ctrl+Y`) | Undo / redo |
| `Ctrl+C` / `Ctrl+V` | Copy / paste a scene or source |
| Arrows | Nudge the selected source |
| `Ctrl++` / `Ctrl+-` | Chat text size |

**Global hotkeys** (Settings → Hotkeys) work with a game in front: push to talk, mute, scenes, break, save the replay, stream markers, start or stop streaming and recording. They read the keyboard without a hook, so they add no latency; the key also reaches the game, so pick one it doesn't use. Windows doesn't deliver keys typed into a program running as administrator unless SignalFrame runs as administrator too.

## Audio

- Each mixer channel has a **filters** button: noise suppression (RNNoise), gate, expander, high/low-pass, 3-band equalizer, de-esser, compressor, gain, limiter, delay, mono and polarity. Reorder them, turn them off or start from a preset (clear voice, noisy room, broadcast voice).
- **+** in the mixer adds the sound of one app (Discord, music, the game) or another microphone, each with its own volume, mute and filters. An app also plays in *System audio*: mute that channel to control them separately.
- **Lower the game while talking** (Settings → Audio) ducks system and app sound while you speak.
- The mixer warns you if you talk while muted during a stream or recording.

## Playing while live

- **Game mode** (Settings → Scenes and game, on by default): with a fullscreen game in front the preview drops to 5 fps. Streaming and recording are not affected.
- **Automatic scenes**: pick a scene for each app and SignalFrame switches when you change to it.
- **Break** (Controls) switches to a break scene and mutes the mic; pressing it again restores both. The **+** in Scenes also adds ready-made scenes (starting soon, be right back, thanks for watching).
- **Instant replay** (Controls) keeps the last 15 s to 10 min in memory, already encoded, and saves them as a video in the recordings folder. While it runs the canvas size can't change.

## Destinations

| Platform | Where to find the key | Notes |
| --- | --- | --- |
| YouTube | **Connect to YouTube**, or YouTube Studio → Go live | Supports HEVC |
| Twitch | **Connect to Twitch**, or Creator Dashboard → Settings → Stream | Up to 8500 kbps. Enhanced Broadcasting optional |
| Kick | Dashboard → Settings → Stream URL & Key | Use the server URL Kick gives you |
| Instagram | instagram.com → Create → Live video | Vertical. Audio is sent at 44.1 kHz, as Instagram requires |
| TikTok | LIVE Studio / LIVE Producer | Needs RTMP access on your account; paste the server URL too |
| X | Media Studio → Producer → Sources | Requires Premium |
| Facebook | [Live Producer](https://www.facebook.com/live/producer) → Streaming software | Up to 9000 kbps |
| LinkedIn | [Events Admin](https://www.linkedin.com/events-admin/?ownerType=member) → your event → Media Studio → Get key | Needs LinkedIn Live access. Paste the ingest URL too: both change with each event. 16:9 only, up to 1080p, 30 fps and 6000 kbps |

The **Destinations** switches work mid-stream: turning one on joins it right away, turning one off asks first and the rest keep streaming. A destination that drops retries after 1, 2, 4 and 8 s, then every 10 s.

All the destinations on a canvas share one encode (except Twitch with Enhanced Broadcasting, which has its own), so its bitrate drops to the lowest limit among the ones turned on: with LinkedIn on, the whole horizontal canvas goes out at 6000 kbps at most.

**LinkedIn** shows a private preview when SignalFrame's signal arrives; nobody sees you until you click **Go live** in Media Studio. To finish, click **End live** there first, then stop streaming in SignalFrame.

## Vertical canvas

Turn it on in **Settings → Video** (1080×1920, 720×1280 or 4:5). It has its own position, crop and visibility for every source, and is encoded separately. In **Settings → Stream**, pick which destinations get it (Instagram and TikTok switch to it automatically). The top bar switches which canvas the preview shows and edits. Recording always uses the main canvas.

To see and arrange a scene vertically without turning it on, click the phone icon in the top bar: nothing is streamed and your destinations don't change.

**YouTube horizontal and vertical at once**: **Settings → Stream → Add YouTube vertical** creates a second YouTube output with its own key. It can go out as a separate live stream (YouTube shows it in the Shorts feed) or as part of the same one: in YouTube Studio's vertical preview, choose **Encoder** and that second key, then click **Go live** once both signals arrive. Chat follows both streams in the same panel, your messages go to both and viewer counts add up.

## Twitch

- **Connect to Twitch** (Settings → Stream → Twitch) opens the browser to authorize SignalFrame; no password is ever typed in the app. The stream key, chat and stream info (title, category, tags, language) appear in the side panel.
- Builds without a built-in Client ID need one: register an app at dev.twitch.tv/console (client type *Public*) and paste its Client ID in Settings → Stream → Twitch.
- Without an account you can still read a chat: type the channel name in the same place.
- **Enhanced Broadcasting**: Twitch picks the qualities it wants for your PC; SignalFrame encodes them all on the GPU's encoder (Twitch supports it on NVIDIA GPUs) and sends them over one connection. With **Dual Format** it also sends the vertical canvas.
- **Test mode**: Twitch receives the stream (Enhanced Broadcasting included) but doesn't publish it or notify followers. Check the result in Twitch Inspector.
- Chat moderation commands (`/ban`, `/slow`, `/raid`…) autocomplete as you type.

## YouTube

**Connect to YouTube** (Settings → Stream → YouTube) signs in with your Google account, fills in the server and key, and adds the live chat to the side panel while a stream is live.

## Chat

- Click a message to show it on stream, with its author's picture and emojis. Click it again (or its ✕ in the preview) to hide it.
- The **Chat** source shows the latest Twitch and/or YouTube messages on the canvas, in one of several styles (bubbles, panel, transparent, light) with adjustable text, colors and spacing. Without a live chat, the preview shows sample messages that never go out on stream.
- Messages removed by moderators disappear from the canvas too.

## Effects and sources

- **Effects** for any source with an image: rounded or circular mask, border, shadow and **background removal** for cameras (no green screen). Also brightness, contrast, saturation, mirror and **chroma key**.
- **Scenes** switch with a cut, fade, fade through black or slide, from 150 ms to 1.5 s.
- **Browser source**: any `http(s)` URL or local HTML file, with a transparent background and custom CSS, at 10–60 fps. It only runs while visible in some scene. Page audio (alerts with sound) goes to the mix as one input shared by all pages; turn on **Mute audio** in a source to leave it out. Enable **Reduce FPS when idle** for mostly static pages. Leave it off for time-sensitive alerts, since lower sampling rates can delay or miss brief changes.

## Recording

`Ctrl+Shift+R` records to MP4 or FLV, reusing the stream's encoded video (no second encode). The MP4 is finalized every few minutes, so a crash or power cut keeps everything up to that point. Recording stops cleanly if less than 2 GB of disk space is left.

## Staying live

- **Adaptive bitrate**: if your upload can't keep up, the bitrate drops until the network recovers, then climbs back. A single slow destination drops frames without hurting the others.
- Cameras, microphones, screen and system audio captures reopen by themselves if Windows stops them or a device is unplugged. A lost encoder session is recreated without cutting the stream.
- **Pre-flight checks** warn about a muted or silent mic, a black source or a destination without a key.
- **Controls → Resync audio and video** flushes the send queues and restarts from a keyframe.
- The status bar shows GPU usage and whether compositing and encoding really run on the GPU and hardware. Click it for details and one-click fixes.

## Importing from OBS

From the app: Settings → General → **Import from OBS**. Or, with SignalFrame closed:

```sh
SignalFrame.exe --import-obs --dry-run   # preview
SignalFrame.exe --import-obs             # import
```

Imports the active OBS profile and scene collection: canvas, encoder, bitrates, recording folder, stream service, Aitum Multistream outputs, microphone and the main canvas's scenes and sources. Your previous settings are backed up first, and a report lists anything without an equivalent. `--obs-dir <folder>` reads another OBS installation.

## Files

- Settings: `%APPDATA%\SignalFrame\config.json` (inside your user profile: it holds your stream keys).
- Settings → General saves a copy of the settings anywhere and restores it. Keys stay encrypted for your Windows user. Before restoring or importing, the current settings are copied next to `config.json`.
- Log: `%LOCALAPPDATA%\SignalFrame\Logs\signalframe.log`.
