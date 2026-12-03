# Contributing to FashionablyQuick

Thanks for helping. Bug reports, ideas, translations and pull requests are all welcome.

FashionablyQuick is a shared Rust core (`crates/fq-core`) with thin apps on top of it: a web app
today, desktop and Android (Tauri) and iOS (SwiftUI) next, plus an optional end-to-end encrypted
sync server. The unreleased 0.1.0 server app is frozen at tag `v0.1.0-legacy`.

## Getting started

```sh
./scripts/setup.sh    # installs the Rust components the project needs
./scripts/doctor.sh   # checks your toolchain
./scripts/test.sh     # runs the tests
```

Before opening a pull request, run `./scripts/check.sh` (everything CI checks) and add a
line under `## [Unreleased]` in `CHANGELOG.md` if users will notice the change.

## Commits

- Use [Conventional Commits](https://www.conventionalcommits.org/): `feat:`, `fix:`, `docs:`,
  `chore:`, `refactor:`, `test:`, `ci:`, `build:`. The changelog is generated from them.
- Sign your commits if you can (`git config commit.gpgsign true`); SSH and GPG signatures both work.
- Keep pull requests focused. Data formats, file names, environment variables and release asset
  names must stay compatible, or the change must say how they migrate.

## Layout

| Path | What it is |
| --- | --- |
| `crates/fq-core` | The shared core: data model, outfit generation, encrypted storage, sync, backups, crypto, 0.1.0 importers |
| `crates/fq-wasm` | The core for the browser (WebAssembly in a Web Worker) |
| `crates/fq-i18n` | Message catalogs and lookup, shared by every app |
| `i18n/<locale>/` | Translations in [Fluent](https://projectfluent.org/) format |
| `server/` | The sync relay, operator page and 0.1.0 migration |
| `web/` | The web app (React); `npm run e2e` runs the two-device browser test |
| `deploy/` | Compose, Portainer, proxy and NAS files |
| `scripts/` | Dev and release scripts; see [scripts/README.md](scripts/README.md) |
| `docs/` | Documentation and artwork |

## Translations

Every user-facing string lives in `i18n/en/fashionablyquick.ftl`; code refers to messages by ID,
never by English text. To add a language, copy `i18n/en/` to `i18n/<locale>/` (for example
`i18n/de/`), translate the values, keep the IDs, and run `./scripts/test.sh`. Only English ships
today.

## Design

The interface follows platform conventions (Apple's Human Interface Guidelines on Apple devices,
Material on Android) with a compact working layout and no marketing screens. All artwork must be
original.

## License

By contributing you agree that your contributions are licensed under the Apache License 2.0.
