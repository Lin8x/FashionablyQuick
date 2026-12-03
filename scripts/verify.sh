#!/usr/bin/env bash
# Checks that a downloaded file is an official FashionablyQuick release.
#
#   ./scripts/verify.sh FashionablyQuick-macOS.dmg              a file from the latest release
#   ./scripts/verify.sh FashionablyQuick.apk --version 0.2.0    a file from a given release
#   ./scripts/verify.sh --image ghcr.io/lin8x/fashionablyquick:0.2.0   a container image
#
# Downloads SHA256SUMS and SHA256SUMS.asc, checks the signature against the official release key
# (docs/release-key.asc, fingerprint in docs/release-key.fingerprint), then the file's SHA-256.
# Works without cloning the repo: curl -fsSL <raw url of this file> | bash -s -- <file>
# There is no release key until the first release (0.2.0), so until then this reports that.
set -euo pipefail
REPO="Lin8x/FashionablyQuick"
RAW="https://raw.githubusercontent.com/$REPO/main"
ok() { printf '\033[32m✓\033[0m %s\n' "$*"; }
die() { printf '\033[31m✗\033[0m %s\n' "$*" >&2; exit 1; }

file=""; version=""; image=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --version) version="${2:?--version needs a value}"; shift 2 ;;
    --image) image="${2:?--image needs a value}"; shift 2 ;;
    -h|--help) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) file="$1"; shift ;;
  esac
done

if [[ -n "$image" ]]; then
  command -v cosign >/dev/null || die "Install cosign: https://docs.sigstore.dev/cosign/system_config/installation/"
  cosign verify "$image" \
    --certificate-identity-regexp "^https://github.com/$REPO/.github/workflows/release.yml@refs/tags/v" \
    --certificate-oidc-issuer https://token.actions.githubusercontent.com >/dev/null
  ok "$image was built and signed by the official release workflow"
  exit 0
fi

[[ -n "$file" && -f "$file" ]] || die "Usage: verify.sh <downloaded file> [--version x.y.z]"
command -v gpg >/dev/null || die "Install GnuPG (gpg) first."
FINGERPRINT="${FQ_FINGERPRINT:-$(curl -fsSL "$RAW/docs/release-key.fingerprint" 2>/dev/null | tr -d ' \n' || true)}"
[[ "$FINGERPRINT" =~ ^[0-9A-F]{40}$ ]] || die "No official release key is published yet, so nothing can be verified. FashionablyQuick has no releases before 0.2.0."

base="https://github.com/$REPO/releases/latest/download"
[[ -n "$version" ]] && base="https://github.com/$REPO/releases/download/v${version#v}"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
export GNUPGHOME="$tmp/gnupg"; mkdir -m 700 "$GNUPGHOME"
curl -fsSL "$RAW/docs/release-key.asc" -o "$tmp/key.asc"
curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS"
curl -fsSL "$base/SHA256SUMS.asc" -o "$tmp/SHA256SUMS.asc"
gpg --quiet --import "$tmp/key.asc" 2>/dev/null
got="$(gpg --with-colons --status-fd 1 --verify "$tmp/SHA256SUMS.asc" "$tmp/SHA256SUMS" 2>/dev/null | awk '/VALIDSIG/ {print $NF; exit}')"
[[ "$got" == "$FINGERPRINT" ]] || die "SHA256SUMS is not signed by the official key ($FINGERPRINT)."
ok "SHA256SUMS is signed by the official FashionablyQuick key $FINGERPRINT"

name="$(basename "$file")"
want="$(awk -v n="$name" '$2 == n || $2 == "*"n {print $1}' "$tmp/SHA256SUMS")"
[[ -n "$want" ]] || die "$name is not part of this release. Pass --version if it's from an older one."
if command -v sha256sum >/dev/null; then have="$(sha256sum "$file" | cut -d' ' -f1)"; else have="$(shasum -a 256 "$file" | cut -d' ' -f1)"; fi
[[ "$have" == "$want" ]] || die "$name does NOT match the official checksum. Don't install it."
ok "$name matches the official checksum"
