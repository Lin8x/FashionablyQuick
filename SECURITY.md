# Security

## Reporting a vulnerability

Please report security problems privately through
[GitHub's private vulnerability reporting](https://github.com/Lin8x/FashionablyQuick/security/advisories/new),
not in a public issue. Include what you found, how to reproduce it, and the version.

You'll get an answer within a week. Fixes go into a new release as soon as possible, with credit
if you'd like it.

## Supported versions

FashionablyQuick is being rebuilt as a local-first app. Nothing has been released yet; the first
release will be 0.2.0. After that, only the latest release gets security fixes.

The unreleased 0.1.0 server app is kept for reference on the
[`legacy`](https://github.com/Lin8x/FashionablyQuick/tree/legacy) branch (tag `v0.1.0-legacy`).
It gets no fixes. Its data can be moved into the new app with the one-time migration that ships
with 0.2.0.

## Encryption

How the rebuilt app encrypts closets, keys, sync batches and backups, with exact byte formats and
the known gaps: [docs/encryption.md](docs/encryption.md). It has not been independently audited.

## What the app does to stay safe

- Your closet lives on your devices, encrypted (XChaCha20-Poly1305); no account is needed.
- Sync and friend shares are end-to-end encrypted. The relay server stores only ciphertext and
  never holds a key that could open it. Removing a device rotates the closet's key.
- Photo processing (background removal, colors) runs on the device. Inspiration search contacts
  Wikimedia Commons or Openverse only when you tap Explore, and sends only what you typed.
- No telemetry. Update checks send no personal data.
- The server keeps the operator password as an Argon2id hash and device tokens and invite codes
  only as hashes, rate-limits sign-in, trusts proxy headers only from `TRUSTED_PROXIES`, and runs
  as a non-root user in a distroless image with no shell.
- Releases will be built only by GitHub Actions; container images are signed with Sigstore cosign
  (keyless) with an SBOM and provenance. The OpenPGP release key for `SHA256SUMS` doesn't exist
  yet; its fingerprint will be published here, in the README and in
  `docs/release-key.fingerprint` before the first release.
- Dependencies are kept up to date by Dependabot.
