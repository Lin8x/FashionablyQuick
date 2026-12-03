#!/usr/bin/env bash
# Checks the toolchain and repository setup, and says what's missing. Changes nothing.
#
#   ./scripts/doctor.sh
. "$(dirname "$0")/_lib.sh"
[[ "${1:-}" =~ ^(-h|--help)$ ]] && { usage; exit 0; }
fail=0
need() { if have "$1"; then ok "$1 $("$@" 2>/dev/null | head -1)"; else warn "missing: $1 ($2)"; fail=1; fi; }
maybe() { if have "$1"; then ok "$1"; else echo "${D}  optional: $1 ($2)${N}"; fi; }

step "Required"
need git --version
need cargo --version
if have rustc; then
  want="$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)"
  got="$(rustc --version | awk '{print $2}')"
  if [[ "$(printf '%s\n%s\n' "$want" "$got" | sort -V | head -1)" == "$want" ]]; then ok "rustc $got (needs $want or newer)"
  else warn "rustc $got is older than $want: run rustup update"; fail=1; fi
fi
cargo fmt --version >/dev/null 2>&1 && ok "rustfmt" || { warn "missing: rustfmt (./scripts/setup.sh)"; fail=1; }
cargo clippy --version >/dev/null 2>&1 && ok "clippy" || { warn "missing: clippy (./scripts/setup.sh)"; fail=1; }

step "Optional now, needed in later phases"
maybe shellcheck "lints the scripts"
maybe gh "status.sh and release.sh read GitHub releases and runs"
maybe jq "status.sh without gh"
maybe gpg "verify.sh checks release signatures"
maybe node "web app (./scripts/build.sh web)"
maybe npm "web app dependencies"
maybe clang "builds SQLite for the web app's WebAssembly core (or use Docker)"
maybe wasm-bindgen "web app bindings (build.sh web installs the pinned version)"
maybe docker "container image, and the web build without clang"
maybe google-chrome "the web app's browser test (or set CHROME_PATH)"
if [[ "$(uname -s)" == Darwin ]]; then maybe xcodebuild "iOS app (phase 6)"; fi

step "Commit signing"
fmt="$(git config gpg.format || echo openpgp)"
if [[ "$(git config commit.gpgsign)" == true ]]; then ok "commits are signed ($fmt)"
else warn "commits aren't signed: see CONTRIBUTING.md"; fi

echo
if (( fail )); then die "Some required tools are missing."; else ok "All required tools are present."; fi
