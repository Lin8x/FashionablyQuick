# Checking a download

Every FashionablyQuick release comes with:

- `SHA256SUMS`: the SHA-256 of every file in the release;
- `SHA256SUMS.asc`: an OpenPGP signature of that list by the **FashionablyQuick release key**
  ("FashionablyQuick Releases <lin8x.github@gmail.com>", Ed25519);
- `release-key.asc`: that public key (also in this repository as `docs/release-key.asc`, with its
  fingerprint in `docs/release-key.fingerprint`, and on keys.openpgp.org);
- build provenance attestations from GitHub for every file, and an SBOM
  (`FashionablyQuick-SBOM.spdx.json`).

> **Before the first release** there is no release key, so nothing can be verified yet; the
> scripts and the app say so rather than pretending.

## The quick way

```sh
./scripts/verify.sh FashionablyQuick-Linux-x86_64.AppImage        # a file from the latest release
./scripts/verify.sh FashionablyQuick.apk --version 0.2.0         # from a given release
```

Without cloning the repository:

```sh
curl -fsSL https://raw.githubusercontent.com/Lin8x/FashionablyQuick/main/scripts/verify.sh | bash -s -- FashionablyQuick-macOS.dmg
```

It downloads the checksum list and signature, checks the signature against the published
fingerprint, then the file's SHA-256, and says plainly if anything doesn't match.

## By hand

```sh
gpg --import release-key.asc
gpg --fingerprint lin8x.github@gmail.com     # compare with docs/release-key.fingerprint
gpg --verify SHA256SUMS.asc SHA256SUMS       # "Good signature from FashionablyQuick Releases"
sha256sum --check --ignore-missing SHA256SUMS
```

On Windows (PowerShell), compare `(Get-FileHash FashionablyQuick-Windows-x64-setup.exe).Hash`
with the file's line in `SHA256SUMS` after checking the signature with Gpg4win.

GitHub's attestations can be checked too:

```sh
gh attestation verify FashionablyQuick-macOS.dmg --repo Lin8x/FashionablyQuick
```

## Android

The APK is signed with the FashionablyQuick release keystore. Its certificate's SHA-256 is in
`docs/android-signing-certificate.sha256` (published with the first release). Obtainium and
AppVerifier can pin it; by hand:

```sh
apksigner verify --print-certs FashionablyQuick.apk | grep SHA-256
```

F-Droid builds the app itself and signs it with its own key, so F-Droid copies show F-Droid's
certificate instead.

## The container image

Images are signed with Sigstore cosign (keyless), tied to this repository's release workflow:

```sh
./scripts/verify.sh --image ghcr.io/lin8x/fashionablyquick:0.2.0
```

which runs

```sh
cosign verify ghcr.io/lin8x/fashionablyquick:0.2.0 \
  --certificate-identity-regexp '^https://github.com/Lin8x/FashionablyQuick/.github/workflows/release.yml@refs/tags/v' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

## In the app

**Settings → About → Check a download** shows the release key fingerprint built into the app,
and the app checks every update it installs against it (see [updating.md](updating.md)).

## If something doesn't match

Don't install it. Download again from <https://github.com/Lin8x/FashionablyQuick/releases> and
check again; if it still fails, please report it privately (see [SECURITY.md](../SECURITY.md)).
