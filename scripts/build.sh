#!/usr/bin/env bash
# Builds the project.
#
#   ./scripts/build.sh [core]     the Rust workspace, optimized (default)
#   ./scripts/build.sh debug      the Rust workspace, debug
#
# Targets for later phases (web, server, docker, desktop installers, android, ios) say which
# phase adds them.
. "$(dirname "$0")/_lib.sh"
case "${1:-core}" in
  -h|--help) usage ;;
  core) run cargo build --workspace --locked --release ;;
  debug) run cargo build --workspace --locked ;;
  web|server|docker) not_yet "The $1 build" 3 ;;
  app|desktop|deb|rpm|appimage|dmg|msi|nsis|android) not_yet "The $1 build" 4 ;;
  ios|ios-xcode) not_yet "The iOS build" 6 ;;
  *) die "Unknown target: $1 (see ./scripts/build.sh --help)" ;;
esac
