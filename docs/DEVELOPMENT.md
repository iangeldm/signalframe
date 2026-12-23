# Development

Requires Windows 10 (2004) or 11, stable Rust with the MSVC toolchain and the Windows SDK (Visual Studio Build Tools: `rc.exe` and `fxc.exe`).

```sh
cargo run --release          # run
cargo fast                   # incremental development build, then run ./target/debug/signalframe
cargo test                   # tests, including UI tests in a headless window (run them in debug)
python scripts/make-brand.py  # regenerate every logo format from assets/brand/signalframe.png
./scripts/licenses.sh        # regenerate THIRD_PARTY_LICENSES.md after changing dependencies
python scripts/check-docs.py  # check the links between documents
./scripts/install.ps1        # install target/release for the current user, with shortcuts
./scripts/bench.ps1          # CPU, memory and GPU of a fixed scene, against a baseline
./scripts/release.ps1 0.9.0  # publish a release (see below)
```

`build.rs` embeds the icon and version in the executable. `SIGNALFRAME_WARP=1` composites with Direct3D's software rasterizer (WARP), for machines without a GPU.

## Platform credentials

Twitch and YouTube sign-in need OAuth apps of your own. They are not in the code, so a fork can't present itself as this app. Put them in `.env.local` (ignored by git); `build.rs` embeds them at compile time:

```sh
SIGNALFRAME_TWITCH_CLIENT_ID=...
SIGNALFRAME_YOUTUBE_CLIENT_ID=...
SIGNALFRAME_YOUTUBE_CLIENT_SECRET=...
```

Environment variables with the same names work too, at build time or at run time. If you create `.env.local` after a build, `touch build.rs`.

- **Twitch**: register an app at [dev.twitch.tv/console/apps](https://dev.twitch.tv/console/apps) with client type **Public** (`http://localhost` works as redirect URL). Sign-in uses the OAuth device code flow.
- **YouTube**: create an OAuth client of type **Desktop app** in [Google Cloud Console](https://console.cloud.google.com/apis/credentials), enable **YouTube Data API v3** and add your account as a test user. The secret of a desktop client is not confidential. It can also be set in **Settings → Stream**. The live chat is polled (5 quota units per request, 10,000 a day by default): every 4 s while busy, up to 12 s when quiet.

## Continuous integration

Every push to `main` and every pull request runs [`ci.yml`](../.github/workflows/ci.yml). On a release commit, its last job (**Release**) publishes the version once every check passes; on any other commit that job shows as skipped, which is expected.

| Check | What it guarantees | Run it locally |
| --- | --- | --- |
| Clippy | No warnings, and a `SAFETY` comment on every `unsafe` block | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Tests | Unit and interface tests | `cargo test --workspace --locked` |
| Licenses and sources | Dependencies come from crates.io with licenses compatible with the GPL-3.0 ([`deny.toml`](../deny.toml)) | `cargo deny check licenses bans sources` |
| Documentation links | Links between documents, images and sections work | `python scripts/check-docs.py` |

[`audit.yml`](../.github/workflows/audit.yml) looks for known vulnerabilities in the dependencies every Monday and whenever `Cargo.lock` changes. It is separate so that a new advisory doesn't block an unrelated change.

The runners have no GPU: they composite with WARP and skip the tests that need a hardware encoder (`--cfg no_hw_encoder`). Run `cargo test` on a PC with a GPU before publishing.

## Releases

```sh
./scripts/release.ps1 0.9.0      # set the version, commit "chore(release): v0.9.0" and push
./scripts/release.ps1 -DryRun    # only build and zip the current version in dist/
```

The release commit goes through the same [`ci.yml`](../.github/workflows/ci.yml). When every check passes, its **Release** job builds the app on a Windows runner, tags `vX.Y.Z` and publishes the GitHub release with `SignalFrame-X.Y.Z-windows-x64.zip`, its SHA-256 and notes grouped from the conventional commits since the previous tag. The Action needs the `SIGNALFRAME_TWITCH_CLIENT_ID` repository secret (and, optionally, `SIGNALFRAME_YOUTUBE_CLIENT_ID` / `SIGNALFRAME_YOUTUBE_CLIENT_SECRET`).

Builds from the Action are not signed; the release notes explain how to get past SmartScreen. Locally, `scripts/package.ps1` (behind `-DryRun`) signs `SignalFrame.exe` with `signtool` when `SIGNALFRAME_SIGN_CERT` holds the thumbprint of a code-signing certificate in your certificate store.

Which number to bump, how tags are created and the full flow are in [VERSIONING.md](VERSIONING.md).

### How the app updates

The app asks GitHub for the latest release when it opens and every 6 hours (**Settings → General → Check for updates**; release builds only). If it's newer, an **Update** button shows up in the title bar that opens the release page so you can download the zip. The app never downloads or replaces itself.

The profile remembers the last version that opened it (`last_version`). When a newer one opens it, the app reads the notes of every release in between from GitHub and shows them as a timeline.

## Website

[`web/`](../web) is the project site: plain HTML, CSS and JS, served as static assets by a Cloudflare Worker ([`web/wrangler.jsonc`](../web/wrangler.jsonc)). Preview it with any static server and publish it by hand with:

```sh
cd web && npx wrangler deploy
```

## Diagnostics

The app logs to `%LOCALAPPDATA%\SignalFrame\Logs\signalframe.log` (`SIGNALFRAME_LOG_DIR` to change it): streams starting and stopping, every destination's connections and reconnections, adaptive bitrate changes, devices and captures that reopen, and the exact thread and location of a crash. `SIGNALFRAME_CONFIG_DIR` uses an alternative settings folder.

`SIGNALFRAME_UPDATE_FROM=0.1.0` makes the app look for updates as if it were that version, to rehearse an update against the latest release.

`SIGNALFRAME_FAULTS` simulates failures to rehearse recovery (seconds after each capture starts; each happens once): `screen-stop`, `camera-stall`, `mic-stall`.

```sh
$env:SIGNALFRAME_FAULTS = 'screen-stop=15,camera-stall=20,mic-stall=25'; .\target\release\signalframe.exe
```

End-to-end test without the UI (composites, encodes, records and streams):

```sh
cargo run -- --selftest --secs 5 rtmp://127.0.0.1:1935/live
cargo run -- --selftest --list    # detected displays, windows, cameras and microphones
SIGNALFRAME_FRAME_TIMINGS=1 cargo run --release -- --selftest --1080p60 --secs 10   # per-frame timings
cargo run --release -- --selftest --1080p60 --secs 20 --measure-metal --video clip.mp4 --image logo.png
cargo run --release -- --selftest --1080p60 --secs 12 --video clip.mp4 --reveal --transition
```

For repeatable comparisons use the same local files, output settings and preview size. `--measure-metal` (the name comes from the macOS version) reports accumulated compositor GPU time in `ns` and the number of scaled previews: subtract two samples after warm-up, divide the difference in `ns` by the elapsed seconds and by 1,000,000 to get GPU ms/s. The CPU and memory samples cover the app process only (one core = 100%), not the WebView2 processes. Use `--cover --remove-bg` with a video to exercise covered sources or `--browser-adaptive` with a browser source to exercise idle capture.

The headless test requests a full-size preview. Use `cargo test --locked gpui_displays_program` to check color bars and one-pixel lines through GPUI itself. Use `--reveal` to remove an opaque cover halfway through a recording and verify that the video resumes in sync with its audio.

Other selftest options include `--hevc`, `--software`, `--flv`, `--camera`, `--mic`, `--display`, `--window <id>`, `--video <path>`, `--browser <url>`, `--effects`, `--remove-bg`, `--vertical`, `--late-vertical`, `--preview-vertical`, `--transition`, `--chat <interval-ms>`, `--snapshot <file.png>`.

Long-running tests:

```sh
cargo test --locked day_long_recording -- --ignored                        # 26 h of accelerated recording index
cargo test --locked repeated_publications_release_native_sessions -- --ignored   # 50 stream/record start-stops
cargo test --release ui_frame_costs -- --ignored --nocapture               # CPU per window repaint
```

## How it stays light

- Capture, compositing, preview and encoding share Direct3D 11 textures: video stays on the GPU. The compositor writes NV12, the format the encoder takes.
- An unchanged scene isn't recomposited; a still web page doesn't count as a change.
- Expensive work only exists while used: the vertical encoder, background removal and each web page. With no preview, stream or recording, capture slows down and the camera eventually stops.
- The preview pauses when the window is hidden. Eco mode caps updates at 30 fps. Window panels are cached views (see `vendor/gpui-pre/MIDULIVE.md`), and the preview is drawn without copies (see `vendor/gpui-pre-windows/MIDULIVE.md`).
- Own RTMP/RTMPS client and MP4/FLV muxers, no ffmpeg. Each destination writes straight from the shared packet buffer.
- Audio devices are listed again only when Windows says they changed, and a minimized window barely wakes up.
- Chat clients and dropped destinations sleep until there is something to do.

## Architecture

```
src/
  config.rs            persistent settings (scenes, sources, destinations, output)
  config/filters.rs    audio filters, their parameters and presets
  i18n.rs              English / Spanish UI text
  package.rs           .sfpack export and import (ZIP, optional encryption)
  obs_import.rs        OBS profile and scene import
  update.rs            new versions and release notes from GitHub
  oauth.rs             token store shared by Twitch and YouTube
  engine/
    core.rs            compositing thread (two canvases, transitions), encoding, adaptive bitrate, stats
    compositor.rs      Direct3D 11 → NV12 compositing (masks, borders, shadows, person cutout)
    segment.rs         background removal (ONNX Runtime + DirectML)
    browser.rs         browser source (offscreen WebView2)
    devices.rs         screen and window capture, audio (WASAPI) and camera (Media Foundation)
    video_encoder.rs   Media Foundation encoders (H.264 / HEVC)
    enhanced.rs        Twitch Enhanced Broadcasting (multitrack Enhanced RTMP)
    audio.rs           mixer and AAC (Media Foundation)
    filters.rs         audio filter chain
    voice.rs           voice processing
    sounds.rs          soundboard
    replay.rs          instant replay
    rtmp.rs, flv.rs    RTMP(S) client, FLV / AMF0
    output.rs          multistream fan-out with reconnection
    recorder.rs        MP4 / FLV recording
  twitch/              OAuth (device code), Helix API, IRC chat, chat commands
  youtube/             OAuth (PKCE, local port), Data API, chat polling
  kick/                read-only chat and viewers, from the public website (no official API)
  ui/                  GPUI interface
vendor/gpui-pre/       GPUI 0.3.12 with performance patches (see its MIDULIVE.md)
crates/platform/       safe wrappers over Windows APIs (Direct3D 11, Media Foundation, WASAPI, WebView2): all `unsafe` FFI lives here
```

The app crate has no `unsafe` code: `src/main.rs` declares `#![forbid(unsafe_code)]`. Everything that needs it (Win32 and COM calls, mapped texture memory) lives in `crates/platform`, with a `SAFETY` comment on every block (`cargo clippy -p signalframe-platform -- -W clippy::undocumented_unsafe_blocks`).

## Translations

Every visible string carries both languages next to the code that uses it: `tr("Escenas", "Scenes")` for fixed text and `trf!("{n} fuentes", "{n} sources")` for formatted text. Tests run in Spanish. Logs and the `--selftest` / `--import-obs` command-line output are not translated.

## Third-party licenses

[`THIRD_PARTY_LICENSES.md`](../THIRD_PARTY_LICENSES.md) lists the licenses of every Rust crate in the app, the Lucide icons (ISC) and the trademark notice for platform logos; `package.ps1` copies it into the zip. Regenerate it with `./scripts/licenses.sh` (needs `cargo install --locked cargo-about --features cli`). `vendor/gpui-pre` and `vendor/gpui-pre-windows` are copies of GPUI (Apache-2.0) with the changes described in their `MIDULIVE.md`.

Pending work is listed in [ROADMAP.md](ROADMAP.md).
