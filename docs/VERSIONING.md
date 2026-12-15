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

Every release has an annotated tag `vMAJOR.MINOR.PATCH` on the commit that set the version. **Do not create it by hand**: the release workflow creates it, and it refuses to publish a version whose tag already exists.

History:

- `v0.1.0` to `v0.4.0` — the versions of the upstream project (Midulive) this fork started from. Their tags live in that repository, not here.
- `v0.5.0` — first SignalFrame release: the Windows port, up to date with Midulive 0.4.0, under its own name and logo.

## Publishing a version

1. Make sure `main` has everything you want and CI is green.
2. From `main`, run:

   ```powershell
   ./scripts/release.ps1 0.6.0
   ```

   It writes the version in `Cargo.toml` and `Cargo.lock`, makes the commit `chore(release): v0.6.0` and pushes it.
3. The [Release workflow](../.github/workflows/release.yml) builds on Windows, creates the tag `v0.6.0` and publishes the GitHub release with the zip, its SHA-256 and the notes from the commits since the previous tag.

`./scripts/release.ps1 -DryRun` only builds and packages the current version into `dist/`, without publishing.

The first release (`0.5.0`) is already set in `Cargo.toml`: run `./scripts/release.ps1 0.5.0` and it will make an empty `chore(release): v0.5.0` commit instead of a bump.
