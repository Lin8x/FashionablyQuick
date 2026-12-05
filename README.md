<p align="center"><img src="docs/images/logo.svg" width="128" height="128" alt="FashionablyQuick icon"></p>

<h1 align="center">FashionablyQuick</h1>

<p align="center">A private wardrobe and cosmetics app: catalogue what you own, compose outfits and choose what to wear.</p>

<p align="center">
  <a href="https://github.com/Lin8x/FashionablyQuick/actions/workflows/ci.yml"><img src="https://github.com/Lin8x/FashionablyQuick/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache-2.0"></a>
</p>

> [!NOTE]
> **FashionablyQuick 0.2.2 is out**, the first release of the rebuild: Windows, macOS, Linux,
> Android, the web app and the server image. Store and package-manager listings (Flathub, winget,
> F-Droid and the rest) aren't submitted yet, and the iPhone app ships with 0.3.0.

## Contents

- [What it does](#what-it-does)
- [Screenshots](#screenshots)
- [How it keeps your closet yours](#how-it-keeps-your-closet-yours)
- [Download](#download)
- [Run your own server](#run-your-own-server)
- [Check a download](#check-a-download)
- [Updates and backups](#updates-and-backups)
- [Build from source](#build-from-source)
- [Platforms](#platforms)
- [Documentation](#documentation)
- [Contributing](#contributing)
- [License](#license)

## What it does

- **Closet.** Clothing, footwear, accessories and cosmetics with photos, colors, styles, tags,
  sizes and availability. Backgrounds are removed on your device; colors come from the garment,
  never the background.
- **Today.** Outfit suggestions from what's available, with layers, piece counts, five cohesion
  levels and palette directions. Strict by default; "allow closest match" explains any shortfall.
- **Outfits** on a simple silhouette, **wear history**, optional **measurements**, and
  **Inspiration** from Wikimedia Commons and Openverse (only when you tap Explore).
- **Friends.** Share chosen items or outfits read-only with a friend's devices.

## Screenshots

<p align="center">
  <img src="docs/images/screen-closet-on-b.png" width="49%" alt="The closet with one item, a blue shirt with its background removed">
  <img src="docs/images/screen-item.png" width="49%" alt="Editing an item: photo with the background removed, name, category and colors">
</p>
<p align="center">
  <img src="docs/images/screen-start.png" width="49%" alt="The start screen: start a new closet, add this device, or start from a backup">
  <img src="docs/images/screen-sync.png" width="49%" alt="Settings, Sync and devices: the server, devices and their fingerprints">
</p>

## How it keeps your closet yours

- **Local-first, no account.** Your closet lives on your device, encrypted, and works offline.
- **End-to-end encrypted sync** between your devices through a server you run (or one you're
  invited to). The server stores only ciphertext; its operator manages invites, quotas and
  devices but can't read closets. Removing a device replaces the closet's key.
- **Read-only friend shares**, encrypted for your friend's devices, revocable.
- **Keys in your device's keystore** (Keychain, Credential Manager, Secret Service, Android
  Keystore), with an optional passphrase or fingerprint/face lock.
- **Encrypted backups** to a file, on a schedule, or to your own SFTP, WebDAV, HTTP or
  S3-compatible storage.
- **No tracking.** No analytics, ads or crash reporting. See [docs/privacy.md](docs/privacy.md).

Details: [docs/encryption.md](docs/encryption.md). It hasn't been independently audited.

## Download

Every release has these files under the same names, so the links always give the newest
release. How to install each, and what each package manager does: [docs/installing.md](docs/installing.md).

<p align="center">
  <a href="https://github.com/Lin8x/FashionablyQuick/releases/latest/download/FashionablyQuick-Windows-x64-setup.exe"><img src="docs/images/get-windows.svg" height="56" alt="Get it for Windows"></a>
  <a href="https://github.com/Lin8x/FashionablyQuick/releases/latest/download/FashionablyQuick-macOS.dmg"><img src="docs/images/get-mac.svg" height="56" alt="Get it for Mac"></a>
  <a href="https://github.com/Lin8x/FashionablyQuick/releases/latest/download/FashionablyQuick-Linux-x86_64.AppImage"><img src="docs/images/get-appimage.svg" height="56" alt="Get the AppImage"></a>
  <a href="https://github.com/Lin8x/FashionablyQuick/releases/latest/download/FashionablyQuick.apk"><img src="docs/images/get-android.svg" height="56" alt="Get it for Android"></a>
</p>
<p align="center">
  <a href="https://github.com/Lin8x/FashionablyQuick/releases/latest/download/FashionablyQuick-Linux-x86_64.deb"><img src="docs/images/get-deb.svg" height="48" alt="Debian and Ubuntu package"></a>
  <a href="https://github.com/Lin8x/FashionablyQuick/releases/latest/download/FashionablyQuick-Linux-x86_64.rpm"><img src="docs/images/get-rpm.svg" height="48" alt="Fedora and openSUSE package"></a>
  <a href="https://github.com/Lin8x/FashionablyQuick/releases/latest/download/FashionablyQuick-Windows-x64.msi"><img src="docs/images/get-msi.svg" height="48" alt="Windows MSI"></a>
  <a href="docs/self-hosting.md"><img src="docs/images/get-docker.svg" height="48" alt="Run the server with Docker"></a>
  <a href="https://github.com/Lin8x/FashionablyQuick/releases/latest"><img src="docs/images/get-github.svg" height="48" alt="All files on GitHub Releases"></a>
</p>

| System | Files |
| --- | --- |
| Windows 10 and 11 | `FashionablyQuick-Windows-x64-setup.exe`, `-x64.msi`, `-arm64-setup.exe`, portable `-x64-portable.zip` and `-arm64-portable.zip` |
| macOS 12 or newer | `FashionablyQuick-macOS.dmg` (Apple silicon and Intel) |
| Linux | `FashionablyQuick-Linux-x86_64` and `-aarch64`: `.AppImage`, `.deb`, `.rpm`, `.tar.gz` |
| Android 8.0 or newer | `FashionablyQuick.apk`, or F-Droid and Obtainium |
| A browser | the web app from any FashionablyQuick server, installable and offline |

Install scripts (per user, verified, `--uninstall`): `install.sh` for Linux and macOS,
`install.ps1` for Windows. Package managers (Homebrew, winget, Scoop, Chocolatey, Flathub, Snap,
AUR, COPR, Nix, F-Droid) list it once 0.2.0 is released and submitted.

## Run your own server

A server adds sync between your devices, the web app for your browsers, and an operator page for
invites and storage. It never sees a closet in readable form.

```sh
docker compose up -d --build
```

Open <http://localhost:3000>. For HTTPS, NAS templates (Unraid, TrueNAS, CasaOS), Portainer,
notifications, the opt-in **Update now** button and moving from 0.1.0, see
[docs/self-hosting.md](docs/self-hosting.md).

## Check a download

Releases come with `SHA256SUMS` signed by the FashionablyQuick release key
([docs/release-key.asc](docs/release-key.asc), fingerprint `B8A0 189C F6A7 AC24 46F0  21C6 5516 7BFB EADD 0E43`), and the container image is signed
with Sigstore cosign. The app checks its own updates; to check a file by hand:

```sh
./scripts/verify.sh FashionablyQuick-macOS.dmg
```

More in [docs/verify.md](docs/verify.md).

## Updates and backups

The apps know how they were installed: package-manager copies show the update command, others
check once a day and install verified updates when you choose, backing your closet up first.
See [docs/updating.md](docs/updating.md). Backups are encrypted and can go to a file, the device,
or your own storage on a schedule: [docs/backups.md](docs/backups.md).

## Build from source

```sh
./scripts/setup.sh            # checks and installs the toolchains
./scripts/build.sh web        # the web app (needs Node 24 and clang, or Docker)
./scripts/dev.sh server       # the server with the web app, at http://127.0.0.1:3000
./scripts/build.sh desktop    # the desktop app and this system's installers (Tauri)
./scripts/build.sh android    # the Android APK (needs the Android SDK and NDK)
./scripts/build.sh ios        # the iPhone app and an unsigned .ipa (macOS, Xcode, xcodegen)
./scripts/check.sh            # everything CI checks
```

## Platforms

| Platform | State |
| --- | --- |
| Web app (installable, offline) | Released (0.2.2) |
| Sync server (Docker, amd64 and arm64) | Released (0.2.2), `ghcr.io/lin8x/fashionablyquick` |
| Windows, macOS, Linux desktop apps (Tauri) | Released (0.2.2) |
| Android (Tauri) | Released (0.2.2), APK; F-Droid and Obtainium listings to come |
| iPhone and iPad (SwiftUI) | In development (builds in CI); ships with 0.3.0 |

Minimums: Windows 10, macOS 12, current Ubuntu LTS and Fedora, Android 8.0, iOS 17 (0.3.0).

The unreleased 0.1.0 server app is frozen on the
[`legacy`](https://github.com/Lin8x/FashionablyQuick/tree/legacy) branch (tag `v0.1.0-legacy`). Its
closets move over through the server's one-time `/migrate` page or a JSON export.

## Documentation

| Document | What it covers |
| --- | --- |
| [docs/installing.md](docs/installing.md) | Downloads, install scripts, package managers |
| [docs/updating.md](docs/updating.md) | How each kind of install updates, channels, rollback |
| [docs/backups.md](docs/backups.md) | Backups, schedules, storage targets, restoring |
| [docs/verify.md](docs/verify.md) | Checking downloads and the container image |
| [docs/privacy.md](docs/privacy.md) | What data goes where |
| [docs/self-hosting.md](docs/self-hosting.md) | Running the server |
| [docs/encryption.md](docs/encryption.md) | Algorithms, keys, formats, known gaps |
| [docs/decisions.md](docs/decisions.md) | Design decisions and their reasons |
| [docs/README.md](docs/README.md) | Everything else |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and [scripts/README.md](scripts/README.md). Changes are
Conventional Commits; [CHANGELOG.md](CHANGELOG.md) is generated from them.

## License

[Apache-2.0](LICENSE). Third-party notices: [NOTICE](NOTICE). Security reports:
[SECURITY.md](SECURITY.md).
