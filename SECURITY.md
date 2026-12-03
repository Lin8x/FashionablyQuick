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

## Design goals

These describe what the rebuild is built to do. Each one will be listed as done here only when it
ships and has tests.

- Your closet lives on your devices. No account is needed to use the app.
- Sync and friend shares are end-to-end encrypted. A server operator manages invites, quotas and
  devices but cannot read anyone's closet or photos.
- Photo background removal and color picking run on the device. Photos are never sent to an
  outside service. Inspiration search contacts Wikimedia Commons or Openverse only when you tap
  Explore, and sends only the words and filters you typed.
- No telemetry. Update checks send no personal data.
- Releases are built by GitHub Actions; `SHA256SUMS` is signed with an OpenPGP release key, and
  container images are signed with Sigstore cosign. The release key does not exist yet; its
  fingerprint will be published here, in the README and in `docs/release-key.fingerprint` before
  the first release.
- Dependencies are kept up to date by Dependabot.
