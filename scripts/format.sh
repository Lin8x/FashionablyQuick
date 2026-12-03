#!/usr/bin/env bash
# Formats the code: Rust with cargo fmt, and the scripts with shfmt when it's installed.
#
#   ./scripts/format.sh
. "$(dirname "$0")/_lib.sh"
[[ "${1:-}" =~ ^(-h|--help)$ ]] && { usage; exit 0; }
run cargo fmt --all
if have shfmt; then run shfmt -w -i 2 -ci scripts/*.sh tests/scripts/*.sh; fi
ok "Formatted"
