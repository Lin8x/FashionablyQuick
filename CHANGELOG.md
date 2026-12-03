# Changelog

All notable changes to FashionablyQuick are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Foundation for the local-first rebuild: Apache-2.0 license, contribution and security policies,
  dev and release scripts, CI, Dependabot, the Rust workspace with `fq-core`, and an English-only
  translation framework.
- New app icon.
- `fq-core`: encryption (XChaCha20-Poly1305 envelopes, Argon2id, X-Wing key exchange, Ed25519 +
  ML-DSA-65 signatures, OS keystore), the closet model and outfit generation ported from 0.1.0,
  an encrypted local database with an op log for sync (hybrid clocks, field-level conflicts,
  tombstones), encrypted backups, and one-time imports from JSON v0 exports and the 0.1.0 Docker
  volume. See [docs/encryption.md](docs/encryption.md).
- Closet key rotation when a device is removed, and read-only friend shares.
- The sync relay server: ciphertext-only storage, signed device sign-in, invite codes, quotas, an
  operator page with TOTP, rate limiting, health and metrics endpoints, and a one-time `/migrate`
  download for each 0.1.0 account.
- The web app on the Rust core (WebAssembly), encrypted in the browser, installable and offline,
  with on-device background removal, sync and pairing, a conflict inbox, encrypted backups to files,
  the browser and your own WebDAV, HTTP or S3-compatible storage, About and diagnostics, a command
  palette and a Match system theme.
- Friend-share screens in the web app, with every web string in the translation catalogs.
- Notifications in the web app: the relay wakes a device with an empty, VAPID-signed Web Push
  message when something arrives for it.
- Opt-in self-update for Docker installs: Update now on the operator page pulls the image and
  replaces the container through the Docker socket, rolling back the container and database if
  the new version isn't healthy. The update commands are always shown to copy.
- A distroless multi-arch Docker image with Compose, Portainer, proxy and NAS files, and a signed
  image publishing workflow.

### Removed

- The 0.1.0 Node server, its accounts, delegated managers and server-side cloud backups. The code
  is frozen at tag `v0.1.0-legacy`.

The unreleased 0.1.0 server app is preserved on the `legacy` branch, tag `v0.1.0-legacy`.
