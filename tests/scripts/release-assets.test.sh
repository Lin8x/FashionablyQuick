#!/usr/bin/env bash
# The shared release file list: stable names, no duplicates, iOS only from 0.3.0.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=../../scripts/release-assets.sh
. scripts/release-assets.sh
fail() { echo "FAIL: $*" >&2; exit 1; }

v2="$(expected_assets 0.2.0)"
v3="$(expected_assets 0.3.0)"
[[ -z "$(sort <<<"$v2" | uniq -d)" ]] || fail "duplicate names in 0.2.0"
[[ -z "$(sort <<<"$v3" | uniq -d)" ]] || fail "duplicate names in 0.3.0"
grep -q 0.2.0 <<<"$v2" && fail "names must not carry the version"
grep -q iOS <<<"$v2" && fail "iOS must not be expected before 0.3.0"
grep -qx FashionablyQuick-iOS.ipa <<<"$v3" || fail "0.3.0 must include the .ipa"
grep -qx FashionablyQuick-iOS.ipa <<<"$(expected_assets 1.0.0)" || fail "1.0.0 must include the .ipa"
grep -qx FashionablyQuick-iOS.ipa <<<"$(expected_assets 0.3.0-rc.1)" || fail "pre-releases parse"
for f in SHA256SUMS SHA256SUMS.asc FashionablyQuick.apk FashionablyQuick-macOS.dmg; do
  grep -qx "$f" <<<"$v2" || fail "missing $f"
done
grep -vqE '^[A-Za-z0-9._-]+$' <<<"$v3" && fail "names must be URL-safe"
[[ "$(./scripts/release-assets.sh 0.2.0)" == "$v2" ]] || fail "running the file prints the same list"
echo "ok: release-assets ($(wc -l <<<"$v2" | tr -d ' ') files for 0.2.0, $(wc -l <<<"$v3" | tr -d ' ') for 0.3.0)"
