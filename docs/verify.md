# Checking a download

Every FashionablyQuick release comes with:

- `SHA256SUMS`: the SHA-256 of every file in the release;
- `SHA256SUMS.asc`: an OpenPGP signature of that list by the **FashionablyQuick release key**
  ("FashionablyQuick Releases <lin8x.github@gmail.com>", Ed25519);
- `release-key.asc`: that public key (also in this repository as `docs/release-key.asc`, with its
  fingerprint in `docs/release-key.fingerprint`, and on keys.openpgp.org);
- build provenance attestations from GitHub for every file, and an SBOM
  (`FashionablyQuick-SBOM.spdx.json`).

> The release key's fingerprint is **`B8A0 189C F6A7 AC24 46F0  21C6 5516 7BFB EADD 0E43`**. Releases before 0.2.2 (the
> unpublished v0.2.0 and v0.2.1 tags) have no signed files.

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
[android-signing-certificate.sha256](android-signing-certificate.sha256):
`DA:D3:75:E9:A4:B0:29:D8:6D:80:5B:DA:C5:49:83:D9:02:D5:C4:79:4C:AD:56:63:A4:88:49:6A:AD:41:54:F2`. Obtainium and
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
