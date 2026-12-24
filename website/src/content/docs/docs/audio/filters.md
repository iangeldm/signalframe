---
title: Audio filters
description: What each filter does, the presets and how to hear yourself while adjusting them.
---

The filters button of each channel opens its chain. The sound goes through them in order, from first to last. You can reorder them, turn them off without removing them and go back to the ones you had.

## Presets

If you don't know where to start, start here:

| Preset          | For                               |
| --------------- | --------------------------------- |
| Clear voice     | A normal room. Clean and even     |
| Noisy room      | Keyboard, fans and street noise   |
| Broadcast voice | A warm, close and very even voice |

## Hear yourself

**Listen** plays your voice through the default Windows output, after the filters, even if the mic is muted on the stream. It turns off when you close the dialog.

:::caution
Wear headphones. With speakers, the mic picks up your own voice again.
:::

## All the filters

| Filter              | What it does                                                          |
| ------------------- | --------------------------------------------------------------------- |
| Gain                | Raises or lowers the volume before the rest                           |
| High-pass (low cut) | Removes lows that aren't voice: plosives, footsteps, hum              |
| Low-pass (high cut) | Removes highs: hiss and clicks                                        |
| Noise suppression   | Separates your voice from fans or a keyboard while you talk           |
| Noise gate          | Mutes the input when you aren't talking. It cuts abruptly             |
| Expander            | Gradually lowers the noise between sentences                          |
| Equalizer           | Three bands: body, clarity and brightness                             |
| Compressor          | Evens out the volume: shouting doesn't clip and quiet words are heard |
| De-esser            | Softens harsh S sounds                                                |
| Limiter             | A ceiling the sound never goes over. It goes last                     |
| Delay (sync)        | Delays the sound up to 2 seconds, to match it with the camera         |
| Mono                | Joins both channels, if you are only heard on one side                |
| Invert polarity     | For two mics that cancel each other out                               |

## An order that works

High-pass, noise suppression, expander, equalizer, de-esser, compressor and limiter. First you clean, then you shape and at the end you control the volume.

## Common problems

- **Metallic voice**: lower the amount of noise suppression.
- **The start of words is cut**: lower the level at which the gate opens, or use the expander.
- **Your lips and your voice don't match**: add a delay to the mic. Cameras usually arrive later than the sound.
