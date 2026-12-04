<p align="center"><img src="docs/images/logo.svg" width="128" height="128" alt="FashionablyQuick icon"></p>

<h1 align="center">FashionablyQuick</h1>

<p align="center">A private wardrobe and cosmetics app: catalogue what you own, compose outfits and choose what to wear.</p>

> [!IMPORTANT]
> FashionablyQuick 0.2.0 is in development and **nothing is released yet**: no downloads, store
> listings or published container images. You can build and run it from this source today.

## What it does

- **Closet.** Clothing, footwear, accessories and cosmetics with photos, colors, styles, tags,
  sizes and availability. Backgrounds are removed on your device; colors come from the garment,
  never the background.
- **Today.** Outfit suggestions from what's available, with layers, piece counts, five cohesion
  levels and palette directions. Strict by default; "allow closest match" explains any shortfall.
- **Outfits** on a simple silhouette, **wear history**, optional **measurements**, and
  **Inspiration** from Wikimedia Commons and Openverse (only when you tap Explore).

## How it keeps your closet yours

- **Local-first, no account.** Your closet lives on your device, encrypted, and works offline.
- **End-to-end encrypted sync** between your devices through a server you run (or one you're
  invited to). The server stores only ciphertext; its operator manages invites, quotas and
  devices but can't read closets. Removing a device replaces the closet's key.
- **Read-only friend shares**, encrypted for your friend's devices, revocable.
- **Encrypted backups** to a file, to the browser's private storage on a schedule, or to your own
  WebDAV, HTTP or S3-compatible storage.

Details: [docs/encryption.md](docs/encryption.md). It hasn't been independently audited.

## Run it

**Web app and sync server (Docker):**

```sh
docker compose up -d --build
```

Then open <http://localhost:3000>. For a server behind HTTPS, NAS templates, the operator page and
moving from 0.1.0, see [docs/self-hosting.md](docs/self-hosting.md).

**From source:**

```sh
./scripts/setup.sh
./scripts/build.sh web        # needs Node 24 and clang (or Docker)
./scripts/dev.sh server       # http://127.0.0.1:3000
./scripts/build.sh desktop    # the desktop app and this system's installers (Tauri)
```

How to install the apps once they're released, and how each package manager updates them:
[docs/installing.md](docs/installing.md).

## Where it's going

| Platform | State |
| --- | --- |
| Web app (installable, offline) | Working, in development |
| Sync server (Docker, amd64 and arm64) | Working, in development |
| Windows, macOS, Linux desktop apps (Tauri) | Building in CI, in development; installers ship with 0.2.0 |
| Android (Tauri) | Builds, in development; ships with 0.2.0 |
| iPhone and iPad (SwiftUI) | Planned for 0.3.0 |

Planned minimums: Windows 10, macOS 12, current Ubuntu LTS and Fedora, Android 8.0, iOS 17.

The unreleased 0.1.0 server app is frozen on the
[`legacy`](https://github.com/Lin8x/FashionablyQuick/tree/legacy) branch (tag `v0.1.0-legacy`). Its
closets move over through the server's one-time `/migrate` page or a JSON export.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md), [scripts/README.md](scripts/README.md) and
[docs/](docs/README.md).

## License

[Apache-2.0](LICENSE). Third-party notices: [NOTICE](NOTICE). Security reports:
[SECURITY.md](SECURITY.md).
