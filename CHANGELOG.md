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

The unreleased 0.1.0 server app is preserved on the `legacy` branch, tag `v0.1.0-legacy`.
