# Installing the apps

> The first release of the rebuild is **0.2.2**. The downloads and install scripts work now; the
> package-manager listings below appear as each is submitted and accepted.

The desktop apps (Windows, macOS, Linux) and the Android app are the same app as the web app, in
a native window, with the core running natively: closets are stored in the app's data folder,
encrypted, and the closet key goes to the system keystore (macOS Keychain, Windows Credential
Manager, the Linux Secret Service such as GNOME Keyring or KWallet). With a passphrase lock, the
key is sealed with the passphrase instead. Closing the window quits the app: there's no tray icon
and nothing runs in the background.

## Downloads

Every release has these files, with the same names each time, so
`https://github.com/Lin8x/FashionablyQuick/releases/latest/download/<file>` always works:

| System | Files |
| --- | --- |
| Windows 10 and 11 | `FashionablyQuick-Windows-x64-setup.exe`, `FashionablyQuick-Windows-x64.msi`, `FashionablyQuick-Windows-arm64-setup.exe`, portable `FashionablyQuick-Windows-{x64,arm64}-portable.zip` |
| macOS 12 or newer | `FashionablyQuick-macOS.dmg` (Apple silicon and Intel) |
| Linux | `FashionablyQuick-Linux-{x86_64,aarch64}.AppImage`, `.deb`, `.rpm`, `.tar.gz` |
| Android 8.0 or newer | `FashionablyQuick.apk` |

### Install scripts

Per user, no administrator rights, safe to run again (it updates), with an uninstall option:

```sh
curl -fsSLO https://github.com/Lin8x/FashionablyQuick/releases/latest/download/install.sh
sh install.sh              # --version X.Y.Z, --uninstall, --uninstall --purge
```

```powershell
irm https://github.com/Lin8x/FashionablyQuick/releases/latest/download/install.ps1 -OutFile install.ps1
.\install.ps1              # -Version X.Y.Z, -Uninstall, -Uninstall -Purge
```

Both check the release's `SHA256SUMS` signature with GnuPG against the release key's fingerprint
written in the script, then the download's SHA-256, and install nothing if either fails.

## Package managers

The manifests are in [packaging/](../packaging/README.md) and are filled in for each release.
A copy installed by a package manager is updated by it; the app shows the command:

| Package manager | Install | Update |
| --- | --- | --- |
| Homebrew (tap `lin8x/tap`) | `brew install --cask lin8x/tap/fashionablyquick` | `brew upgrade fashionablyquick` |
| winget | `winget install Lin8x.FashionablyQuick` | `winget upgrade Lin8x.FashionablyQuick` |
| Scoop | `scoop install fashionablyquick` (from its bucket) | `scoop update fashionablyquick` |
| Chocolatey | `choco install fashionablyquick` | `choco upgrade fashionablyquick` |
| Flathub | `flatpak install flathub io.github.lin8x.fashionablyquick` | `flatpak update io.github.lin8x.fashionablyquick` |
| Snap | `sudo snap install fashionablyquick` | `sudo snap refresh fashionablyquick` |
| AUR | `yay -S fashionablyquick-bin` | `yay -Syu fashionablyquick` |
| Fedora COPR, openSUSE OBS | `sudo dnf install fashionablyquick` after enabling the repository | `sudo dnf upgrade fashionablyquick` |
| Debian, Ubuntu (.deb) | `sudo apt install ./FashionablyQuick-Linux-x86_64.deb` | `sudo apt install --only-upgrade fashionablyquick` |
| Nix | `nix profile install` with [packaging/nix/package.nix](../packaging/nix/package.nix) | `nix profile upgrade fashionablyquick` |
| F-Droid, Obtainium (Android) | from the F-Droid app, or add the repository in Obtainium | through that app |

These listings appear as each one is submitted and accepted; until then, use the downloads.

## Updates

The app works out how it was installed. For package-manager copies it shows the update command.
Copies installed from the downloads (AppImage, Windows installer, macOS disk image, portable
archives, the APK) can update themselves from **Settings → About**:

- It checks GitHub releases once a day at a random time (stable, or beta to include
  pre-releases) and tells you about each new version once. It never installs by itself.
- **Install** downloads the file with `SHA256SUMS` and `SHA256SUMS.asc`, checks the signature
  against the release key built into the app and the file's SHA-256, and copies your closet
  folder to `backups/before-<version>` in the app's data folder first.
- An AppImage is replaced in place (the old one is kept as `.previous`); the Windows installer
  runs and the app restarts; on macOS and Android the verified download opens for you to finish.

Until the release key exists (it's made for the first release), builds contain no key and
installing from the app refuses; checking still works.

## Checking a download by hand

```sh
gpg --import release-key.asc      # compare its fingerprint with the one in Settings → About
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

The release key's fingerprint is `B8A0 189C F6A7 AC24 46F0  21C6 5516 7BFB EADD 0E43` (also in
[release-key.fingerprint](release-key.fingerprint) and Settings → About in the app).
