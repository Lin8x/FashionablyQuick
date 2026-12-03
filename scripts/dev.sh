#!/usr/bin/env bash
# Runs a part of the app with fast feedback while you work.
#
#   ./scripts/dev.sh [core]    rerun the core's tests on every change (needs cargo-watch)
#
# The web app, sync server and platform apps join in later phases.
. "$(dirname "$0")/_lib.sh"
case "${1:-core}" in
  -h|--help) usage ;;
  core) exec ./scripts/test.sh --watch ;;
  web|server) not_yet "dev.sh $1" 3 ;;
  app|android) not_yet "dev.sh $1" 4 ;;
  ios) not_yet "dev.sh ios" 6 ;;
  *) die "Unknown target: $1 (see ./scripts/dev.sh --help)" ;;
esac
