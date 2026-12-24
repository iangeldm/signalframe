# Contributing to SignalFrame

Thanks for taking the time. Bug reports, ideas and pull requests are welcome.

## Report a bug

Open an [issue](https://github.com/iangeldm/signalframe/issues) with your version
(it's in the About window), your GPU, what you did and what happened. Check first
that nobody has reported it. Never paste your stream keys.

Vulnerabilities don't go in issues: follow [SECURITY.md](SECURITY.md).

If it also happens on macOS, it probably belongs to
[Midulive](https://github.com/midudev/midulive), the project this one starts from.

## Send a change

1. Fork the repository and create a branch from `main`: `feat/short-name` or `fix/short-name`.
2. Prepare the project with [Development](docs/DEVELOPMENT.md).
3. Make one change per pull request, with a test when it fits.
4. Run the checks:

   ```sh
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   python scripts/check-docs.py
   ```

5. Open the pull request and explain what changes and how you tried it.

## Commits

[Conventional Commits](https://www.conventionalcommits.org): `type(scope): summary`.
The release notes are built from them; see [Versioning](docs/VERSIONING.md).

## License of your contributions

SignalFrame is under the [GNU GPL v3](LICENSE) with the terms in
[NOTICE.md](NOTICE.md). Your contributions are published under the same terms. Keep
the original copyright notices in the files that come from Midulive.
