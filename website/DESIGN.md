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

- Titles, brand name and version names: Geist Pixel (Square), the pixels of the logo.
- Everything else: Geist, with Segoe UI, the app's font, as fallback. Tabular
  figures in measurements.
- Both are self-hosted in `src/assets/fonts` (SIL Open Font License).

## Shapes

- 6px radius in controls, rows and blocks; 10px in dialogs.

## Motion

- GSAP for interface motion and Three.js for 3D scenes. Both respect
  `prefers-reduced-motion`.
- One big moment: the hero goes from standby to live. The button is held, as in the
  app, and shows its own gesture once.
- On scroll, only two: the screenshot pulls back and the meters fill in steps.

## Components

- **Signal wall** (`scripts/signal-wall.ts`): one cube per pixel, 128 × 72 and
  40 × 72. Standby shows the logo; live, the app's demo scene in relief. It stops
  off screen and falls back to `src/assets/hero.jpg` without WebGL.
- **Title bar**: the section on screen is marked in white, like a selected row.
- **Buttons**: red for the download, white for the rest, 48px high.
- **Switch**: white when on, `switch-off` when off, always with a dark thumb.
- **Meter** (`MeterChart.astro`): 6px columns with a 2px gap. White is SignalFrame
  and `switch-off` the others; the value is always written.
- **Finder** (`FeaturesSection.astro`): the app's Settings, with a sidebar, search
  and one block per feature.
- **Credits**: the only white block of the page, so Midulive isn't missed.
- **Verlun signature**: 136 × 48, on the left of the footer, under the logo.
- **GitHub stars** (`GitHubStars.astro`): the icon and the number, also in the manual.
- **Update notes** (`features/blog`): the version number is the picture, in Geist Pixel.
  A list with dividers, without cards.
- **Manual**: Starlight with this same palette (`src/styles/starlight.css`). Asides are
  gray, and only the ones that warn use red.
