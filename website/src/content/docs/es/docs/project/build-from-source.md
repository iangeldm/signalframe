---
title: Compilar el código
description: Compila SignalFrame, ejecuta las pruebas y usa tus propias credenciales.
---

## Qué necesitas

- Windows 10 (2004) u 11.
- [Rust](https://www.rust-lang.org/) estable con el toolchain MSVC.
- El SDK de Windows, incluido en Visual Studio Build Tools.

## Compilar

```powershell
git clone https://github.com/iangeldm/signalframe
cd signalframe
cargo run --release
```

## Comandos útiles

| Comando                                                          | Qué hace                                  |
| ---------------------------------------------------------------- | ----------------------------------------- |
| `cargo fast`                                                     | Compilación más rápida para desarrollar   |
| `cargo test --workspace --locked`                                | Todas las pruebas                         |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Avisos del código                         |
| `cargo run -- --selftest --secs 5`                               | Compone, codifica y graba sin la interfaz |
| `./scripts/bench.ps1`                                            | CPU, memoria y GPU de una escena fija     |

## Credenciales de Twitch y YouTube

No están en el código. Para iniciar sesión con tu compilación, crea un archivo `.env.local`, que git ignora:

```sh
SIGNALFRAME_TWITCH_CLIENT_ID=...
SIGNALFRAME_YOUTUBE_CLIENT_ID=...
SIGNALFRAME_YOUTUBE_CLIENT_SECRET=...
```

## Variables de entorno

| Variable                 | Qué hace                                                           |
| ------------------------ | ------------------------------------------------------------------ |
| `SIGNALFRAME_CONFIG_DIR` | Usa otra carpeta de ajustes. Ideal para probar sin tocar los tuyos |
| `SIGNALFRAME_LOG_DIR`    | Cambia la carpeta del registro                                     |
| `SIGNALFRAME_WARP=1`     | Compone sin tarjeta gráfica                                        |

El resto está en la [guía de desarrollo](https://github.com/iangeldm/signalframe/blob/main/docs/DEVELOPMENT.md), en inglés.
