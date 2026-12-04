# Dev scripts

Plain bash scripts for building, testing and releasing. Run them from anywhere; each one prints
its usage with `--help`. Targets that belong to a later phase of the rebuild say which phase adds
them instead of pretending to work.

| Script | What it does |
| --- | --- |
| `./scripts/setup.sh` | Install the Rust components (rustfmt, clippy) and fetch dependencies |
| `./scripts/doctor.sh` | Check the toolchain and commit signing; changes nothing |
| `./scripts/dev.sh [core\|server\|web]` | Rerun the core's tests on every change, run the sync relay, or run the web app with hot reload |
| `./scripts/lint.sh` | `cargo fmt --check`, clippy with warnings as errors, `bash -n`, shellcheck, YAML |
| `./scripts/format.sh` | Format Rust (and the scripts, if `shfmt` is installed) |
| `./scripts/test.sh [name\|--watch]` | Rust tests (unit, integration, doc) and the script tests |
| `./scripts/build.sh [core\|debug\|server\|web\|docker]` | Build the workspace, the sync relay, the web app (WebAssembly core + React, into `web/dist`) or the container image |
| `./scripts/check.sh` | Everything CI checks: lint, test, build |
| `./scripts/version.sh [x.y.z]` | Show or set the version (`Cargo.toml`, the one source of truth) |
| `./scripts/status.sh [--no-fetch]` | This checkout, main on GitHub, the latest release and its files, PRs, CI |
| `./scripts/release.sh VERSION\|patch\|minor\|major [--dry]` | Checks, version bump, changelog (git-cliff), signed tag, push, then wait for every release file. Only `--dry` works until the release key exists |
| `./scripts/keys.sh` | **Maintainer, once, in your own terminal.** Makes the OpenPGP release key, its revocation certificate and the Android release keystore; writes an encrypted backup (you type its passphrase) to `~/Lin8x-signing-backup/fashionablyquick/`; stores the GitHub secrets; publishes the public key. Never run by CI or agents |
| `./scripts/package-manifests.sh VERSION SHA256SUMS [OUT]` | Fill the manifests in `packaging/` for a release (the release workflow runs it) |
| `./scripts/verify.sh FILE [--version x.y.z]` | Check a downloaded release file against the signed `SHA256SUMS` |
| `./scripts/clean.sh [--all]` | Remove build output (`--all` also removes `node_modules`) |
| `scripts/release-assets.sh` | The one list of files every release must have, used by `release.sh`, `status.sh` and the release workflow |
