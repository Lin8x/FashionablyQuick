#!/usr/bin/env bash
# Builds the project.
#
#   ./scripts/build.sh [core]     the Rust workspace, optimized (default)
#   ./scripts/build.sh debug      the Rust workspace, debug
#   ./scripts/build.sh server     the sync relay server, optimized
#   ./scripts/build.sh web        the web app (WebAssembly core + React) into web/dist
#
# The web build compiles SQLite to WebAssembly, which needs clang. Without clang it builds the
# core in a rust:slim container (Docker) instead.
#
# Targets for later phases (web, server, docker, desktop installers, android, ios) say which
# phase adds them.
. "$(dirname "$0")/_lib.sh"
WASM_BINDGEN_VERSION=0.2.130

build_wasm() {
  local out=target/wasm32-unknown-unknown/wasm/fq_wasm.wasm
  if have clang && rustup target list --installed 2>/dev/null | grep -q wasm32-unknown-unknown; then
    run cargo build -p fq-wasm --locked --profile wasm --target wasm32-unknown-unknown
  elif have docker; then
    step "No clang here: building the WebAssembly core in a container"
    run docker run --rm -v "$ROOT":/src -v fq-cargo-registry:/usr/local/cargo/registry -w /src rust:slim-bookworm bash -c \
      "apt-get update -qq >/dev/null && apt-get install -y -qq clang >/dev/null && rustup target add wasm32-unknown-unknown >/dev/null && \
       CARGO_TARGET_DIR=/tmp/t cargo build -q -p fq-wasm --locked --profile wasm --target wasm32-unknown-unknown && \
       mkdir -p /src/target/wasm32-unknown-unknown/wasm && cp /tmp/t/wasm32-unknown-unknown/wasm/fq_wasm.wasm /src/$out && chown $(id -u):$(id -g) /src/$out"
  else
    die "Building the web app needs clang (or Docker). See ./scripts/doctor.sh"
  fi
  if ! wasm-bindgen --version 2>/dev/null | grep -q " $WASM_BINDGEN_VERSION"; then
    run cargo install --locked wasm-bindgen-cli --version "$WASM_BINDGEN_VERSION"
  fi
  run wasm-bindgen --target web --out-dir web/src/core/pkg --out-name fq "$out"
}

build_web() {
  build_wasm
  ( cd web && run npm ci --no-audit --no-fund && run node scripts/prepare-assets.mjs && run npm run build )
  ok "web/dist"
}

case "${1:-core}" in
  -h|--help) usage ;;
  core) run cargo build --workspace --locked --release ;;
  debug) run cargo build --workspace --locked ;;
  server) run cargo build -p fq-server --locked --release && ok "target/release/fashionablyquick-server" ;;
  web) build_web ;;
  docker) run docker build -t fashionablyquick:local . ;;
  app|desktop|deb|rpm|appimage|dmg|msi|nsis|android) not_yet "The $1 build" 4 ;;
  ios|ios-xcode) not_yet "The iOS build" 6 ;;
  *) die "Unknown target: $1 (see ./scripts/build.sh --help)" ;;
esac
