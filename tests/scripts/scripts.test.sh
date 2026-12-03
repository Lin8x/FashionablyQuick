#!/usr/bin/env bash
# Every script has usage text, and the version helper reads Cargo.toml.
set -euo pipefail
cd "$(dirname "$0")/../.."
fail() { echo "FAIL: $*" >&2; exit 1; }
for s in setup doctor dev lint format test build check verify status release clean version; do
  [[ -x "scripts/$s.sh" ]] || fail "scripts/$s.sh missing or not executable"
  out="$(NO_COLOR=1 "scripts/$s.sh" --help)" || fail "$s.sh --help failed"
  [[ -n "$out" ]] || fail "$s.sh --help printed nothing"
done
v="$(scripts/version.sh)"
[[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]] || fail "version.sh printed '$v'"
grep -q "^version = \"$v\"" Cargo.toml || fail "version.sh doesn't match Cargo.toml"
out="$(scripts/build.sh ios 2>&1)" && fail "build.sh ios should refuse until phase 6"
grep -q "phase 6" <<<"$out" || fail "build.sh ios should name its phase"
echo "ok: scripts"
