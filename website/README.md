# SignalFrame website

Landing page of [SignalFrame](../README.md), built with [Astro](https://astro.build/),
[Tailwind CSS](https://tailwindcss.com/) 4, [GSAP](https://gsap.com/) and
[Three.js](https://threejs.org/). SignalFrame is a fork of
[Midulive](https://midu.live/) by [midudev](https://github.com/midudev).

<img src="docs/img/preview.png" width="880" alt="The landing page: a horizontal and a vertical canvas made of 3D pixels, next to the headline One signal, every screen">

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

## Updating the content

| What                                                    | Where                                              |
| ------------------------------------------------------- | -------------------------------------------------- |
| Version, size and checksum of the download              | `src/config/release.ts`, after each GitHub Release |
| Measured figures and comparison with OBS and Streamlabs | `src/features/landing/data/performance.ts`         |
| Features                                                | `src/features/landing/data/features.ts`            |
| Platforms and their bitrate limits                      | `src/features/landing/data/platforms.ts`           |

The performance figures come from the [app's README](../README.md#performance).
Streamlabs has no CPU or memory figure because it hasn't been measured.

## Languages

English is the default, at `/`, and Spanish is at `/es`. The first visit of a session
to `/` goes to `/es` when the browser or the time zone is Spanish-speaking; the footer
has a link to change. Both languages are written together, as in the app:
`tr("Download", "Descargar")`, from `src/libs/i18n.ts`.

## Deploy

On Vercel, with `website` as the **Root Directory**. The production domain is read
from the deploy; set `SITE_URL` (see [`.env.example`](.env.example)) to use another
one. Without a domain, as in local builds, the site is marked as noindex.

[PRODUCT.md](PRODUCT.md) covers users, purpose and voice; [DESIGN.md](DESIGN.md),
the visual system. License, security and contributing are the
[repository's](../README.md#documentation).

---

<div align="center">

A project by [Angel DM](https://angeldm.dev)

<a href="https://verlun.com">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../docs/img/verlun-signature-dark.svg">
    <img src="../docs/img/verlun-signature-light.svg" width="136" height="48" alt="Developed by Verlun">
  </picture>
</a>

</div>
