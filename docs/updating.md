# Updating

## The apps

The desktop and Android apps work out how they were installed (**Settings → About → Updates**
shows it) and update the matching way:

| Installed as | How it updates |
| --- | --- |
| AppImage | The app replaces the file after checking it (the old one is kept as `.previous`). AppImage update tools also work: the AppImage carries zsync update information. |
| Windows installer (exe or msi) | The app runs the verified installer, then restarts. |
| macOS disk image | The app downloads and checks the new disk image; open it to finish. |
| Portable zip or tarball | The app downloads and checks the new archive; unpack it over the old one. |
| `.deb` or `.rpm` file | The app checks the new package and installs it through PolicyKit (`pkexec`), which asks for the administrator password; or use the command it shows. |
| A package manager (apt repository, dnf/COPR, zypper/OBS, AUR, Flatpak, Snap, Nix, Homebrew, winget, Scoop, Chocolatey) | The package manager does; the app shows the command. |
| Android APK | The app checks the new APK and hands it to Android's installer, where you confirm. The first time, Android asks to allow installs from FashionablyQuick. |
| F-Droid or Obtainium | That app does; FashionablyQuick has a button to open it. |

**When.** The app checks GitHub releases once a day, at a random time so not everyone asks at
once, and tells you about each new version once. Turn this off in Settings → About. Nothing
installs unless you choose it. **Channels:** *Stable* (default) or *Beta*, which includes
pre-releases.

**Safety.** Before installing, the app downloads the release's `SHA256SUMS` and
`SHA256SUMS.asc`, checks the signature with the release key built into the app, and checks the
download's SHA-256 against the signed list. If either fails, nothing is installed. It then copies
your closet folder to `backups/before-<version>` in the app's data folder, so a version that
can't open your closet can be rolled back by restoring that copy.

Builds from 0.2.2 on carry the release key; builds from source without docs/release-key.asc
can't verify downloads, so they refuse to install and only check.

## The web app

Browsers load the web app from your FashionablyQuick server. When the server has a new version,
the app downloads it in the background and offers **Update ready**; nothing reloads under you.

## The server

```sh
docker compose pull && docker compose up -d
```

With the opt-in **Update now** (the Docker socket mounted), the operator page does this for you
and puts the previous container and database back if the new one isn't healthy. See
[self-hosting.md](self-hosting.md#updating).

## Versions

FashionablyQuick follows semantic versioning; what changed is in
[CHANGELOG.md](../CHANGELOG.md). A newer database is never opened by an older version: the
server refuses to start, and the apps keep the pre-update copy described above.
