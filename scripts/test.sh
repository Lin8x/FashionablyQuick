#!/usr/bin/env bash
# Runs the tests: the Rust workspace (unit, integration and doc tests) and the script tests in
# tests/scripts.
#
#   ./scripts/test.sh            everything
#   ./scripts/test.sh NAME       only Rust tests whose name contains NAME
#   ./scripts/test.sh --watch    rerun on change (needs cargo-watch)
. "$(dirname "$0")/_lib.sh"
case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  --watch) have cargo-watch || die "Install cargo-watch: cargo install cargo-watch"; exec cargo watch -x "test --workspace" ;;
  "") ;;
  *) run cargo test "${WORKSPACE[@]}" --locked -- "$1"; exit ;;
esac
run cargo test "${WORKSPACE[@]}" --locked
step "Script tests"
for t in tests/scripts/*.test.sh; do run bash "$t"; done
ok "All tests passed"
