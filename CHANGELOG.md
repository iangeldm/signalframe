# Changelog

The notable changes of each version. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org). The full notes are in
[Releases](https://github.com/iangeldm/signalframe/releases).

## [Unreleased]

### Added

- `website/`: new website, live at <https://signal-frame-live.vercel.app>. Landing
  page with a 3D hero, the comparison with OBS and Streamlabs, downloads and the
  credits to Midulive. In English and in Spanish (`/es`), chosen from the browser.
- Manual at `/docs`, with 30 pages in each language and a search box.
- Blog at `/blog`, with an update note for each version since `0.5.0`.
- "Developed by Verlun" signature in the README and the website.

### Removed

- `web/`, the previous static site.

### Changed

- README with the shared structure, `CONTRIBUTING.md` and this changelog.

## [0.8.1] - 2026-12-23

### Fixed

- Sources under a locked overlay can be moved and resized.

## [0.8.0] - 2026-12-23

### Added

- Change the screen, window, camera or file of a source from its properties.

## [0.7.1] - 2026-12-23

### Fixed

- The links point to this repository.
- Security updates of `serde_json` and `url`.

## [0.7.0] - 2026-12-23

First public release. Before it, `0.1.0` to `0.4.0` are versions of
[Midulive](https://github.com/midudev/midulive), and `0.5.0` and `0.6.0` were
never published.
