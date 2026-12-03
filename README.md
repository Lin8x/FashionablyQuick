<p align="center"><img src="docs/images/logo.svg" width="128" height="128" alt="FashionablyQuick icon"></p>

<h1 align="center">FashionablyQuick</h1>

<p align="center">A private wardrobe and cosmetics app: catalogue what you own, compose outfits and choose what to wear.</p>

> [!IMPORTANT]
> FashionablyQuick is being rebuilt as a local-first app, and **nothing is released yet**. The
> first release will be 0.2.0. There are no downloads, store listings or container images until
> then; the buttons below appear only when each one is real.

## What's changing

The first version (unreleased 0.1.0) was a self-hosted server with accounts, and the server could
see every photo. The rebuild keeps the closet, outfit generation, palette rules and interface, and
changes where your data lives:

- **Local-first.** Your closet lives on your devices and works offline, with no account.
- **One core, every platform.** A shared Rust core runs the data model, storage, outfit search,
  sync and encryption for desktop (Windows, macOS, Linux), Android, iOS and the web.
- **End-to-end encrypted sync and sharing.** An optional self-hosted server relays encrypted
  changes between your devices and read-only shares with friends. The server operator manages
  invites, quotas and devices but cannot read closets.
- **On-device photo processing.** Background removal and color picking never send a photo
  anywhere.

The 0.1.0 server app is frozen on the [`legacy`](https://github.com/Lin8x/FashionablyQuick/tree/legacy)
branch (tag `v0.1.0-legacy`). Its code (`apps/`, `packages/`, `workers/`, `deploy/`, `Dockerfile`)
is still in this tree while it is ported, and is removed piece by piece as the rebuild replaces it. 0.2.0 will include a one-time migration from an existing `closet`
Docker volume and from JSON v0 exports.

## Planned platforms

| Platform | Planned minimum |
| --- | --- |
| Windows | 10 |
| macOS | 12 |
| Linux | Current Ubuntu LTS and Fedora |
| Android | 8.0 (API 26) |
| iOS / iPadOS | 17 (0.3.0) |
| Web | Current browsers, installable as a PWA |
| Server | Docker (amd64, arm64) |

## Development

```sh
./scripts/setup.sh
./scripts/doctor.sh
./scripts/test.sh
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and [scripts/README.md](scripts/README.md).

## License

[Apache-2.0](LICENSE). Security reports: see [SECURITY.md](SECURITY.md).
