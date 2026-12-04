# Packaging

Manifests for each place FashionablyQuick is distributed, filled in per release by
[scripts/package-manifests.sh](../scripts/package-manifests.sh) from the release's signed
`SHA256SUMS` (placeholders like `@VERSION@` and `@SHA256:<file>@`). File names follow
[scripts/release-assets.sh](../scripts/release-assets.sh). Nothing here is submitted anywhere
automatically; submitting is a maintainer step after a release.

| Folder | For |
| --- | --- |
| `install.sh`, `install.ps1` | The install scripts attached to each release (checksum and GnuPG verified, per user, `--uninstall`) |
| `linux/` | Desktop entry and AppStream metainfo (Flathub, distributions) |
| `aur/` | `fashionablyquick-bin` PKGBUILD for the Arch User Repository |
| `rpm/`, `obs/` | RPM spec for Fedora COPR and the openSUSE Build Service |
| `flatpak/` | Flathub manifest |
| `snap/` | snapcraft.yaml |
| `nix/` | Nix package (wraps the AppImage) |
| `homebrew/` | Cask for the `lin8x/tap` tap |
| `winget/` | Windows Package Manager manifests |
| `scoop/` | Scoop bucket manifest |
| `chocolatey/` | Chocolatey package |
| `fdroid/` | F-Droid metadata (F-Droid builds from source) |
| `obtainium/` | Obtainium app configuration |
| `altstore/` | AltStore source (a placeholder: the iPhone and iPad app ships in 0.3.0) |

`tests/scripts/package-manifests.test.sh` renders them all with a fake checksum list and checks
that nothing is left unfilled and every download they name is a released file.
