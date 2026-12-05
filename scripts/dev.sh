#!/usr/bin/env bash
# Runs a part of the app with fast feedback while you work.
#
#   ./scripts/dev.sh [core]    rerun the core's tests on every change (needs cargo-watch)
#   ./scripts/dev.sh server    run the sync relay on http://127.0.0.1:3000 with data in ./data
#   ./scripts/dev.sh web       run the web app with hot reload (http://127.0.0.1:5173); run the
#                              server too for sync. Build the core once first: build.sh web
#
# The desktop and phone apps join in later phases.
. "$(dirname "$0")/_lib.sh"
case "${1:-core}" in
  -h|--help) usage ;;
  core) exec ./scripts/test.sh --watch ;;
  server) DATA_DIR="${DATA_DIR:-data}" exec cargo run -p fq-server ;;
  web)
    [[ -f web/src/core/pkg/fq.js ]] || die "Build the WebAssembly core first: ./scripts/build.sh web"
    cd web && exec npm run dev ;;
  app|android) not_yet "dev.sh $1" 4 ;;
  ios) die "Build with ./scripts/build.sh ios-xcode, then open ios/FashionablyQuick.xcodeproj in Xcode (see ios/BUILD-iOS.md)." ;;
  *) die "Unknown target: $1 (see ./scripts/dev.sh --help)" ;;
esac
