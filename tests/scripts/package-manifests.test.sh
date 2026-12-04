#!/usr/bin/env bash
# Package manifests: every placeholder fills from a release's SHA256SUMS, every download they name
# is in the release file list, and the JSON ones parse.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=../../scripts/release-assets.sh
. scripts/release-assets.sh
fail() { echo "FAIL: $*" >&2; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
while read -r f; do
  printf '%s  %s\n' "$(printf '%s' "$f" | sha256sum | cut -d' ' -f1)" "$f"
done < <(expected_assets 0.3.0-beta.1) >"$tmp/SHA256SUMS"
NO_COLOR=1 ./scripts/package-manifests.sh 0.3.0-beta.1 "$tmp/SHA256SUMS" "$tmp/out" >/dev/null || fail "rendering"
[[ -f "$tmp/out/aur/PKGBUILD" && -f "$tmp/out/winget/Lin8x.FashionablyQuick.installer.yaml" ]] || fail "missing output"
grep -q 'pkgver=0.3.0~beta.1' "$tmp/out/aur/PKGBUILD" || fail "pacman version"
grep -q 'versionCode: 3000' "$tmp/out/fdroid/io.github.lin8x.fashionablyquick.yml" || fail "Android version code"
deb=$(printf '%s' FashionablyQuick-Linux-x86_64.deb | sha256sum | cut -d' ' -f1)
grep -q "$deb" "$tmp/out/aur/PKGBUILD" || fail "checksum not filled"
grep -q "$(tr a-f A-F <<<"$(printf '%s' FashionablyQuick-Windows-x64-setup.exe | sha256sum | cut -d' ' -f1)")" \
  "$tmp/out/winget/Lin8x.FashionablyQuick.installer.yaml" || fail "winget wants upper-case hashes"
for j in scoop/fashionablyquick.json obtainium/fashionablyquick.json; do
  python3 -c 'import json, sys; json.load(open(sys.argv[1]))' "$tmp/out/$j" || fail "$j isn't JSON"
done
# Every download URL in the manifests is a released file.
released=$(expected_assets 0.3.0)
grep -rhoE 'releases/download/v[^/]+/[A-Za-z0-9._-]+' "$tmp/out" | sed 's#.*/##' | sort -u | while read -r f; do
  grep -qx "$f" <<<"$released" || fail "manifests download $f, which releases don't have"
done
# A file that isn't in SHA256SUMS fails loudly.
grep -v Linux-x86_64.deb "$tmp/SHA256SUMS" >"$tmp/short"
if NO_COLOR=1 ./scripts/package-manifests.sh 0.3.0 "$tmp/short" "$tmp/out2" >/dev/null 2>&1; then fail "a missing checksum must fail"; fi
echo "ok: package manifests ($(find "$tmp/out" -type f | wc -l | tr -d ' ') files)"
