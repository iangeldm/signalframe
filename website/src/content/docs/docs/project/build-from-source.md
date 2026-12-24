---
title: Build from source
description: Compile SignalFrame, run the tests and use your own credentials.
---

## What you need

- Windows 10 (2004) or 11.
- Stable [Rust](https://www.rust-lang.org/) with the MSVC toolchain.
- The Windows SDK, included in Visual Studio Build Tools.

## Compile

```powershell
git clone https://github.com/iangeldm/signalframe
cd signalframe
cargo run --release
```

## Useful commands

| Command                                                          | What it does                                        |
| ---------------------------------------------------------------- | --------------------------------------------------- |
| `cargo fast`                                                     | Faster build for development                        |
| `cargo test --workspace --locked`                                | All the tests                                       |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Code warnings                                       |
| `cargo run -- --selftest --secs 5`                               | Composes, encodes and records without the interface |
| `./scripts/bench.ps1`                                            | CPU, memory and GPU of a fixed scene                |

## Twitch and YouTube credentials

They are not in the code. To sign in with your build, create a `.env.local` file, which git ignores:

```sh
SIGNALFRAME_TWITCH_CLIENT_ID=...
SIGNALFRAME_YOUTUBE_CLIENT_ID=...
SIGNALFRAME_YOUTUBE_CLIENT_SECRET=...
```

## Environment variables

| Variable                 | What it does                                                           |
| ------------------------ | ---------------------------------------------------------------------- |
| `SIGNALFRAME_CONFIG_DIR` | Uses another settings folder. Ideal for testing without touching yours |
| `SIGNALFRAME_LOG_DIR`    | Changes the folder of the log                                          |
| `SIGNALFRAME_WARP=1`     | Composes without a graphics card                                       |

The rest is in the [development guide](https://github.com/iangeldm/signalframe/blob/main/docs/DEVELOPMENT.md).
