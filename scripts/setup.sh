#!/usr/bin/env bash
# Installs what the project needs to build and test: the Rust components (rustfmt, clippy) and
# the crate dependencies. Safe to run again.
#
#   ./scripts/setup.sh
. "$(dirname "$0")/_lib.sh"
[[ "${1:-}" =~ ^(-h|--help)$ ]] && { usage; exit 0; }
have cargo || die "Install Rust first: https://rustup.rs"
if have rustup; then
  run rustup component add rustfmt clippy
else
  warn "rustup not found; make sure rustfmt and clippy are installed."
fi
run cargo fetch --locked
have shellcheck || warn "Optional: install shellcheck so ./scripts/lint.sh can check the scripts."
ok "Ready. Next: ./scripts/doctor.sh, then ./scripts/test.sh"
