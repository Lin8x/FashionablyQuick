#!/usr/bin/env bash
# Removes build output: target/, release/ and dist/.
#
#   ./scripts/clean.sh          build output
#   ./scripts/clean.sh --all    also node_modules/
. "$(dirname "$0")/_lib.sh"
[[ "${1:-}" =~ ^(-h|--help)$ ]] && { usage; exit 0; }
run cargo clean
run rm -rf release dist
[[ "${1:-}" == --all ]] && run rm -rf node_modules
ok "Clean"
