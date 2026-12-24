# Design

## Direction

The page looks like the app: black stage, a single gray for surfaces, white to
operate and red only for what matters. It must not look like a generic SaaS page
with gradients and glowing cards.

The source is the app's
[design system](../DESIGN.md).

## Colors

Defined once, in `src/styles/global.css`.

| Token              | Value     | Use                               |
| ------------------ | --------- | --------------------------------- |
| `stage`            | `#000000` | Page background                   |
| `surface`          | `#0C0C0C` | Panels and blocks                 |
| `fill`             | `#1F1F1F` | Hover, tags and grouped controls  |
| `border`           | `#242424` | Borders and dividers              |
| `switch-off`       | `#6B6B6B` | Switches that are off             |
| `muted`            | `#A3A3A3` | Secondary text                    |
| `text`             | `#F5F5F5` | Text                              |
| `control`          | `#F5F5F5` | Secondary buttons and selection   |
| `control-hover`    | `#DCDCDC` | Hover of white controls           |
| `control-pressed`  | `#C4C4C4` | Pressed white controls            |
| `on-control`       | `#0A0A0A` | Text on white                     |
| `on-control-muted` | `#525252` | Secondary text on white           |
| `brand`            | `#E50B16` | Main action, with white text      |
| `brand-hover`      | `#FF1F2A` | Hover of the main action          |
| `brand-pressed`    | `#8E050C` | Pressed main action               |
| `live`             | `#FF3B47` | Live text and indicators on black |
| `warning`          | `#FF9BA1` | Warnings                          |

- No greens or yellows, and no new grays.
- Red is never decoration.
- No gradients or shadows to separate sections.

## Typography

- Headings and body: Segoe UI, the app's font, with the system font as fallback.

## Shapes

- 6px radius in controls, rows and blocks; 10px in dialogs.

## Motion

- GSAP for interface motion and Three.js for 3D scenes. Both respect
  `prefers-reduced-motion`.

## Components

<!-- Completed by /impeccable document once they exist. -->
