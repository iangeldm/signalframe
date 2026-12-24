# Versioning and releases

SignalFrame follows [Semantic Versioning](https://semver.org): `MAJOR.MINOR.PATCH`, with an optional pre-release suffix (`0.3.0-beta.1`).

The single source of truth is `version` in the root [`Cargo.toml`](../Cargo.toml). The About window, the Windows file properties, the zip name and the release notes all read it from there.

## Which number to bump

While the app is `0.x`, the API of the config file and the UI can still change:

| Change                                                        | Bump    | Commit type that signals it            |
| ------------------------------------------------------------- | ------- | -------------------------------------- |
| Breaking change in the saved config or in how the app behaves | `MINOR` | `feat!:` / `BREAKING CHANGE:` footer   |
| New feature                                                   | `MINOR` | `feat:`                                |
| Bug fix, performance, internal work                           | `PATCH` | `fix:`, `perf:`, `refactor:`, `build:` |
| Docs, tests, CI only                                          | none    | `docs:`, `test:`, `ci:`, `chore:`      |

From `1.0.0` on, breaking changes bump `MAJOR`. Pre-releases (`-beta.N`, `-rc.N`) sort before the final version.

Commits follow [Conventional Commits](https://www.conventionalcommits.org): `type(scope): summary`. The release notes are built from them.

## Tags

Every release has a tag `vMAJOR.MINOR.PATCH` on its `chore(release)` commit. **Do not create it by hand**: the release workflow creates it, and it refuses to publish a version whose tag already exists.

History:

- `v0.1.0` to `v0.4.0` — the versions of the upstream project (Midulive) this fork started from. Their tags live in that repository, not here.
- `0.5.0` — the Windows port under its own name and logo. It was never published.
- `0.6.0` — the new interface. Only installed locally, never published.
- `v0.7.0` — first public release.
- `v0.7.1` — security fixes in two dependencies.
- `v0.8.0` — change what a source shows from its properties.
- `v0.8.1` — sources under a locked overlay can be moved and resized in the preview.

## Publishing a version

1. Make sure `main` has everything you want and [CI](DEVELOPMENT.md#continuous-integration) is green.
2. From `main`, run:

   ```powershell
   ./scripts/release.ps1 0.9.0
   ```

   It writes the version in `Cargo.toml` and `Cargo.lock`, makes the commit `chore(release): v0.9.0` and pushes it.
3. The [CI workflow](../.github/workflows/ci.yml) runs every check and then its **Release** job builds on Windows, creates the tag `v0.9.0` and publishes the GitHub release with the zip, its SHA-256 and the notes from the commits since the previous tag.

`./scripts/release.ps1 -DryRun` only builds and packages the current version into `dist/`, without publishing.

If the workflow fails, nothing is published. For a problem outside the code, such as a missing secret, rerun the failed job from GitHub. For one in the code, commit the fix and run `release.ps1` again with the same number: when the version is already in `Cargo.toml`, it makes an empty `chore(release)` commit instead of a bump.

The notes list every `feat`, `fix` and `perf` commit since the previous tag. Read them once published and trim them if needed: the app shows the first ones after updating.

Then update the website: the download and a new update note. The steps are in its [README](../website/README.md#after-each-version).
