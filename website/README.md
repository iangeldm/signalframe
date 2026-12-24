# SignalFrame website

Landing page, manual and update notes of [SignalFrame](../README.md), built with
[Astro](https://astro.build/), [Starlight](https://starlight.astro.build/),
[Tailwind CSS](https://tailwindcss.com/) 4, [GSAP](https://gsap.com/) and
[Three.js](https://threejs.org/). SignalFrame is a fork of
[Midulive](https://midu.live/) by [midudev](https://github.com/midudev).

Live at **[signal-frame-live.vercel.app](https://signal-frame-live.vercel.app)**.

[<img src="docs/img/preview.webp" width="880" alt="The SignalFrame website: the headline One signal, every screen next to the logo made of red and white 3D pixels">](https://signal-frame-live.vercel.app)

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

### After each version

1. Update `src/config/release.ts`.
2. Write the update note, `v1-2-3.md`, in `src/content/blog/en` and in
   `src/content/blog/es`. The fields are in `src/content.config.ts`: `previous` links the
   code comparison and `published: false` is for versions without a release.
3. If something works differently, change its page of the manual.

### Manual

The pages are in `src/content/docs/docs` (English, at `/docs`) and
`src/content/docs/es/docs` (Spanish, at `/es/docs`), with the same file names. The
sidebar is in `src/config/starlight.ts`. It covers the same as the
[guide](../docs/GUIDE.md) of the repository: change both. `python scripts/check-docs.py`,
from the root, also checks the links between pages.

### GitHub stars

The number is asked for when the site is built and refreshed in the browser, at most every
ten minutes. If GitHub doesn't answer, only the icon shows.

## Languages

English is the default, at `/`, and Spanish is at `/es`. The first page of a session
goes to its version under `/es` when the browser or the time zone is Spanish-speaking; the footer
has a link to change. Both languages are written together, as in the app:
`tr("Download", "Descargar")`, from `src/libs/i18n.ts`.

## Deploy

On Vercel, with `website` as the **Root Directory**. The production domain is read
from the deploy; set `SITE_URL` (see [`.env.example`](.env.example)) to use another
one. Without a domain, as in local builds, the site is marked as noindex.

Commits that change nothing in `website` don't deploy: `ignoreCommand` in
[`vercel.json`](vercel.json) compares with the last successful deploy of the branch.

Each part of the site has its spec, in Spanish, in [`specs/`](specs/01-proyecto-astro.md).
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
