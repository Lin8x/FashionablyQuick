# Contributing to FashionablyQuick

Thanks for helping. Bug reports, ideas, translations and pull requests are all welcome.

FashionablyQuick is in the middle of a rebuild: a shared Rust core (`crates/fq-core`) with thin
apps on top of it (Tauri for desktop and Android, SwiftUI for iOS, a PWA for the web) and an
optional end-to-end encrypted sync server. The previous server app is frozen on the
[`legacy`](https://github.com/Lin8x/FashionablyQuick/tree/legacy) branch, and its code is still in
this tree while it is ported (see the last rows of the layout table).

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
| `crates/fq-core` | The shared core: data model, storage, outfit generation, sync, crypto |
| `crates/fq-i18n` | Message catalogs and lookup, shared by every app |
| `i18n/<locale>/` | Translations in [Fluent](https://projectfluent.org/) format |
| `scripts/` | Dev and release scripts; see [scripts/README.md](scripts/README.md) |
| `docs/` | Documentation and artwork (most `docs/*.md` still describe 0.1.0) |
| `apps/`, `packages/contracts/`, `workers/`, `tests/*.test.js`, `deploy/` | The 0.1.0 Node server app, kept for porting; not built by CI |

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
