#!/usr/bin/env bash
# Runs a part of the app with fast feedback while you work.
#
#   ./scripts/dev.sh [core]    rerun the core's tests on every change (needs cargo-watch)
#   ./scripts/dev.sh server    run the sync relay on http://127.0.0.1:3000 with data in ./data
#
# The web app, sync server and platform apps join in later phases.
. "$(dirname "$0")/_lib.sh"
case "${1:-core}" in
  -h|--help) usage ;;
  core) exec ./scripts/test.sh --watch ;;
  server) DATA_DIR="${DATA_DIR:-data}" exec cargo run -p fq-server ;;
  web) not_yet "dev.sh web" 3 ;;
  app|android) not_yet "dev.sh $1" 4 ;;
  ios) not_yet "dev.sh ios" 6 ;;
  *) die "Unknown target: $1 (see ./scripts/dev.sh --help)" ;;
esac
