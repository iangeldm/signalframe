# SignalFrame website

Landing page of [SignalFrame](../README.md), built with [Astro](https://astro.build/),
[Tailwind CSS](https://tailwindcss.com/) 4, [GSAP](https://gsap.com/) and
[Three.js](https://threejs.org/). The project is configured; the landing page is
still to be designed.

## Getting started

Requires Node.js ≥ 26.13.0 and pnpm.

```bash
cd website
pnpm install
pnpm dev
```

The project runs at `http://localhost:4321`.

| Command               | What it does                                   |
| --------------------- | ---------------------------------------------- |
| `pnpm dev`            | Development server                             |
| `pnpm build`          | Production build                               |
| `pnpm preview`        | Serves the build locally                       |
| `pnpm check`          | Type checking                                  |
| `pnpm eslint`         | Lint the whole project                         |
| `pnpm prettier`       | Format the code                                |
| `pnpm prettier:check` | Check the format without changes               |
| `pnpm icons`          | Generates the PNG icons from `public/icon.svg` |

## Deploy

On Vercel, with `website` as the **Root Directory**. The production domain is read
from the deploy; set `SITE_URL` (see [`.env.example`](.env.example)) to use another
one. Without a domain, as in local builds, the site is marked as noindex.

[PRODUCT.md](PRODUCT.md) covers users, purpose and voice; [DESIGN.md](DESIGN.md),
the visual system. License, security and contributing are the
[repository's](../README.md#documentation).
