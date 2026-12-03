#!/usr/bin/env bash
# Builds the project.
#
#   ./scripts/build.sh [core]     the Rust workspace, optimized (default)
#   ./scripts/build.sh debug      the Rust workspace, debug
#   ./scripts/build.sh server     the sync relay server, optimized
#   ./scripts/build.sh web        the web app (WebAssembly core + React) into web/dist
#   ./scripts/build.sh desktop    the desktop app and this system's installers (Tauri): deb, rpm
#                                 and AppImage on Linux, dmg on macOS, msi and exe on Windows
#   ./scripts/build.sh deb|rpm|appimage|dmg|msi|nsis   one installer
#   ./scripts/build.sh android    the Android app (APK), needs the Android SDK and NDK
#
# The web build compiles SQLite to WebAssembly, which needs clang. Without clang it builds the
# core in a rust:slim container (Docker) instead.
#
# iOS (SwiftUI) arrives in 0.3.0.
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

tauri_cli() {
  have cargo-tauri || run cargo install --locked tauri-cli --version "^2"
}

build_desktop() {
  [[ -f web/dist/index.html ]] || build_web
  tauri_cli
  ( cd native && run cargo tauri build "$@" )
  ok "installers in target/release/bundle/"
}

build_android() {
  [[ -n "${ANDROID_HOME:-}" && -n "${NDK_HOME:-}" ]] || die "Set ANDROID_HOME and NDK_HOME (see ./scripts/doctor.sh)"
  [[ -f web/dist/index.html ]] || build_web
  tauri_cli
  [[ -d native/gen/android ]] || ( cd native && run cargo tauri android init --ci )
  ( cd native && run cargo tauri android build --apk "${@}" )
  ok "APKs in native/gen/android/app/build/outputs/apk/"
}

case "${1:-core}" in
  -h|--help) usage ;;
  core) run cargo build "${WORKSPACE[@]}" --locked --release ;;
  debug) run cargo build "${WORKSPACE[@]}" --locked ;;
  server) run cargo build -p fq-server --locked --release && ok "target/release/fashionablyquick-server" ;;
  web) build_web ;;
  docker) run docker build -t fashionablyquick:local . ;;
  app|desktop) build_desktop ;;
  deb|rpm|appimage|dmg|msi|nsis) build_desktop --bundles "$1" ;;
  android) build_android ;;
  ios|ios-xcode) not_yet "The iOS build" 6 ;;
  *) die "Unknown target: $1 (see ./scripts/build.sh --help)" ;;
esac
