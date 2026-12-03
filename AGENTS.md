# FashionablyQuick: agent notes

FashionablyQuick is being rebuilt as a local-first wardrobe and cosmetics app. Read
[README.md](README.md), [CONTRIBUTING.md](CONTRIBUTING.md) and [scripts/README.md](scripts/README.md)
first.

## Where things are

- `crates/fq-core`: the shared Rust core. All product rules (taxonomy, cohesion and palette
  scoring, bounded outfit search, strict versus closest-match generation), storage, sync and
  crypto go here, not into an app.
- `crates/fq-i18n` and `i18n/en/*.ftl`: every user-facing string, by message ID. English only.
- `scripts/`: one script per task. `scripts/release-assets.sh` is the single list of release file
  names; never change a name once released.
- The unreleased 0.1.0 Node server app is still in this tree while it is ported: `apps/`,
  `packages/contracts/`, `workers/`, `tests/*.test.js`, `deploy/`, `Dockerfile`, `compose.yaml`,
  `package.json` and most of `docs/`. Its full contract (UX rules, generation semantics, data
  rules) is the `AGENTS.md` at tag `v0.1.0-legacy`; the `legacy` branch is the frozen snapshot.
  Port the product rules into `fq-core`; don't copy the server-centric architecture. Remove each
  0.1.0 part once its replacement lands.

## Rules

- App ID `io.github.lin8x.fashionablyquick`. First release 0.2.0; iOS ships in 0.3.0.
- Local-first, no account; sync and friend shares end-to-end encrypted. The server operator role
  manages invites, quotas, devices and updates and cannot read closets.
- Photos never leave the device for processing. Inspiration search runs only on an explicit tap
  and sends only the typed query and filters.
- Conventional Commits, signed. Don't merge, generate release or signing keys, publish images, or
  submit to any store without the maintainer's explicit go-ahead.
- Keep secrets, real data, databases, backups and models out of the repository.
- Don't describe planned work as done. Docs say what exists today.
