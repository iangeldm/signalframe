---
title: Sources
description: Every type of source and how to place it on the canvas.
---

## Types

| Source        | What it shows                                  |
| ------------- | ---------------------------------------------- |
| Screen        | A whole monitor                                |
| Window        | A single window, even if another one covers it |
| Video device  | A webcam or a capture card                     |
| Image         | A picture from your PC                         |
| Video         | A video file, with its sound                   |
| Color         | A flat color                                   |
| Text          | A text you write                               |
| Countdown     | The time left, for example, to start           |
| Browser       | A web page: alerts, overlays, widgets          |
| Chat          | The latest messages of your chats              |
| Chat message  | The message you choose to highlight            |
| Twitch alerts | Subscriptions and gifts, only on Twitch        |

## Place them

- **Drag** to move and pull a corner to resize. They snap to the edges and the center.
- **`Shift`** while resizing: free proportions.
- **Arrows**: small steps.
- **The order of the list** decides which one is in front.
- **Lock position** in the ones you don't want to move. Clicks go through locked sources, which is handy with a fullscreen overlay.

Dragging inside the selected source moves it even if another one covers it. A click without dragging selects the one in front.

## Change what they show

Open the properties with a double click, or with the sliders icon, and pick another screen, window, device or file. The position, size, crop and effects stay as they were. The same goes for a captured window that was closed.

## Browser

Accepts any `http` or `https` address, or a local HTML file with **File…**. The background is transparent, you can add your own CSS and it goes from 10 to 60 fps.

- It only runs while it is visible in some scene.
- Its sound goes into the mix, in one channel shared by all the pages. To leave one out, turn on **Mute audio** in its properties.
- **Reduce FPS when idle** saves work on pages that barely move. Leave it off for alerts: it can delay or miss brief changes.

:::tip
A web overlay with constant animation is usually what uses the most CPU in a scene. If you need to save, start there.
:::
