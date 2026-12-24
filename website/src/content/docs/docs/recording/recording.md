---
title: Recording
description: Format, quality, pause and what happens if the power goes out.
---

`Ctrl+Shift+R` or the button in Controls. You can record with or without streaming.

## Quality

It is chosen in **Settings → Recording**:

| Quality                         | When                                                                              |
| ------------------------------- | --------------------------------------------------------------------------------- |
| High quality (recommended)      | For editing or uploading later. It uses its own encoder, separate from the stream |
| Very high quality (large files) | For editing and small text, nearly without loss                                   |
| Same as stream                  | Reuses the video of the stream, with no extra work for the encoder                |

You can save in MP4 or FLV. If a player doesn't open your videos, choose H.264 instead of HEVC as the codec.

## Pause

**Pause** stops writing and then continues **in the same file**, without a gap. The stream doesn't notice. If the recording shares its encoder with the stream, it can take up to 2 seconds to resume.

## If something fails

- The MP4 is finalized every few minutes. After a crash or a power cut you keep everything up to that point.
- With less than 2 GB free on the disk, the recording stops cleanly.

## Keep in mind

The main canvas is always recorded, not the vertical one.
