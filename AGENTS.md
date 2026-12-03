# FashionablyQuick: agent notes

A local-first wardrobe and cosmetics app. Read [README.md](README.md),
[CONTRIBUTING.md](CONTRIBUTING.md), [docs/README.md](docs/README.md) and
[scripts/README.md](scripts/README.md) first.

## Where things are

- `crates/fq-core`: the shared Rust core. Product rules (taxonomy, cohesion and palette, bounded
  outfit search, strict versus closest match), the encrypted replica (SQLite, op log, HLC sync,
  conflicts, key rotation, friend shares), backups, crypto, and the 0.1.0 importers. Rules go here,
  not into an app.
- `crates/fq-wasm`: the core for the browser (runs in a Web Worker, OPFS storage).
- `crates/fq-i18n` and `i18n/en/*.ftl`: every user-facing string, by message ID. English only.
- `server/`: the sync relay (axum, SQLite), operator page, `/migrate`, serves `web/dist`.
- `web/`: the web app (React). `src/api.ts` answers the screens' API calls from the local core.
- `deploy/`, `Dockerfile`, `compose.yaml`: self-hosting. `docs/self-hosting.md` explains them.
- The 0.1.0 Node app and its rules are frozen at tag `v0.1.0-legacy`. Generator scripts in
  `tests/legacy/` produced the fixtures that pin 0.1.0 behaviour.

## Rules

- App ID `io.github.lin8x.fashionablyquick`. First release 0.2.0; iOS (SwiftUI) ships in 0.3.0.
- Local-first, no account. Sync and friend shares are end-to-end encrypted; the server operator
  manages invites, quotas, devices and updates and can't read closets.
- Photos never leave the device for processing. Inspiration search runs only on an explicit tap
  and sends only the typed query and filters.
- RustCrypto/dalek crates only; no hand-written crypto. Keep docs/encryption.md exact.
- Conventional Commits, SSH-signed, directly on main (no feature branches). Push after each step
  once `./scripts/check.sh` passes.
- Don't generate release or signing keys, publish images or submit to stores without the
  maintainer's explicit go-ahead.
- Keep secrets, real data, databases, backups and models out of the repository.
- Don't describe planned work as done. Record measurements before claiming them.
