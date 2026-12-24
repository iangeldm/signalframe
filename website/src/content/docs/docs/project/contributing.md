---
title: Contributing
description: Report a bug, propose a change and understand the version numbers.
---

## Report a bug

Open an [issue](https://github.com/iangeldm/signalframe/issues) with your version, your graphics card, what you did and what happened. First check that nobody has reported it.

Vulnerabilities are reported [in private](https://github.com/iangeldm/signalframe/security). If the problem also happens on macOS, it probably belongs to [Midulive](https://github.com/midudev/midulive).

## Send a change

1. Fork the repository and create a branch from `main`: `feat/short-name` or `fix/short-name`.
2. [Prepare the project](/docs/project/build-from-source).
3. Make one change per pull request, with a test when it fits.
4. Run the checks:

   ```sh
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   python scripts/check-docs.py
   ```

5. Explain what changes and how you tried it.

Commits follow [Conventional Commits](https://www.conventionalcommits.org): the release notes are built from them.

## Version numbers

SignalFrame uses [Semantic Versioning](https://semver.org). While it is `0.x`, new features raise the middle number and fixes raise the last one. Each version is explained in the [blog](/blog).

## Improve this manual

At the bottom of each page there is a link to edit it on GitHub. The pages are in `website/src/content/docs`, in English and in Spanish: change both.
