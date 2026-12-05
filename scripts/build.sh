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
#   ./scripts/build.sh ios        the iPhone and iPad app (macOS with Xcode and xcodegen): the Rust
#                                 core as FqFFI.xcframework, Swift bindings, the Xcode project,
#                                 a simulator build and an unsigned .ipa in dist/
#   ./scripts/build.sh ios-xcode  the Xcode project as a zip (dist/FashionablyQuick-iOS-Xcode.zip)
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
  ( cd native && run cargo tauri android build --apk )
  ok "APKs in native/gen/android/app/build/outputs/apk/"
}

build_ios_core() {
  [[ "$(uname -s)" == Darwin ]] || die "The iOS build needs macOS with Xcode."
  have xcodegen || die "Install xcodegen (brew install xcodegen)."
  local targets=(aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios)
  rustup target add "${targets[@]}" >/dev/null
  for t in "${targets[@]}"; do
    run env IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build -p fq-ffi --locked --profile ios --target "$t"
  done
  rm -rf ios/Generated ios/FqFFI.xcframework target/ios-headers target/ios-sim
  run cargo run -q -p fq-ffi --features bindgen --bin uniffi-bindgen -- generate \
    --library target/aarch64-apple-ios/ios/libfq_ffi.a --language swift --out-dir ios/Generated
  mkdir -p target/ios-headers target/ios-sim
  mv ios/Generated/fq_ffiFFI.h target/ios-headers/
  mv ios/Generated/fq_ffiFFI.modulemap target/ios-headers/module.modulemap
  run lipo -create target/aarch64-apple-ios-sim/ios/libfq_ffi.a target/x86_64-apple-ios/ios/libfq_ffi.a \
    -output target/ios-sim/libfq_ffi.a
  run xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/ios/libfq_ffi.a -headers target/ios-headers \
    -library target/ios-sim/libfq_ffi.a -headers target/ios-headers \
    -output ios/FqFFI.xcframework
  mkdir -p ios/Resources
  [[ -f docs/release-key.fingerprint ]] && cp docs/release-key.fingerprint ios/Resources/release-key.fingerprint
  local v; v="$(version)"
  ( cd ios && run env FQ_VERSION="${v%%-*}" FQ_BUILD="$(git rev-list --count HEAD)" xcodegen generate --quiet )
}

build_ios() {
  build_ios_core
  local d=build/ios
  ( cd ios && run xcodebuild -project FashionablyQuick.xcodeproj -scheme FashionablyQuick -configuration Release \
      -sdk iphoneos -destination 'generic/platform=iOS' -derivedDataPath "$d" \
      CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY="" build )
  # An unsigned .ipa: Payload/FashionablyQuick.app, zipped. Sideloading tools (AltStore,
  # SideStore, Sideloadly) sign it with your own Apple ID.
  rm -rf build/ipa && mkdir -p build/ipa/Payload dist
  cp -R "ios/$d/Build/Products/Release-iphoneos/FashionablyQuick.app" build/ipa/Payload/
  ( cd build/ipa && run zip -qry ../../dist/FashionablyQuick-iOS.ipa Payload )
  ok "dist/FashionablyQuick-iOS.ipa (unsigned)"
}

build_ios_xcode() {
  [[ -d ios/FqFFI.xcframework ]] || build_ios_core
  mkdir -p dist
  rm -f dist/FashionablyQuick-iOS-Xcode.zip
  ( run zip -qry dist/FashionablyQuick-iOS-Xcode.zip ios -x 'ios/build/*' )
  ok "dist/FashionablyQuick-iOS-Xcode.zip (open ios/FashionablyQuick.xcodeproj; see ios/BUILD-iOS.md)"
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
  ios) build_ios ;;
  ios-xcode) build_ios_xcode ;;
  *) die "Unknown target: $1 (see ./scripts/build.sh --help)" ;;
esac
