#!/usr/bin/env bash
# Shows or sets the app version (Cargo.toml [workspace.package] version, the one source of truth).
#
#   ./scripts/version.sh            print the version
#   ./scripts/version.sh 0.2.0      set it
. "$(dirname "$0")/_lib.sh"
case "${1:-}" in
  "") version ;;
  -h|--help) usage ;;
  *)
    [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || die "Not a version: $1"
    sed -i.bak '/^\[workspace.package\]/,/^\[/{s/^version = ".*"/version = "'"$1"'"/;}' Cargo.toml && rm Cargo.toml.bak
    cargo update --workspace --quiet --offline 2>/dev/null || cargo update --workspace --quiet
    ok "Version is now $(version)"
    ;;
esac
