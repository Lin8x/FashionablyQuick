#!/usr/bin/env bash
# The files every FashionablyQuick release must have. The one list, shared by scripts/release.sh
# (which waits for them), scripts/status.sh (which checks the latest release has them) and the
# release workflow.
#
#   source scripts/release-assets.sh; expected_assets 0.2.0
#   ./scripts/release-assets.sh 0.2.0          print the list
#
# Names are stable and carry no version, so .../releases/latest/download/<name> always works.
# Never rename a file once it has been released: download links and updaters depend on it.
expected_assets() {
  local v="${1:?expected_assets VERSION}"
  local core="${v%%[-+]*}" major minor
  IFS=. read -r major minor _ <<<"$core"
  printf '%s\n' \
    FashionablyQuick-Windows-x64-setup.exe FashionablyQuick-Windows-x64.msi \
    FashionablyQuick-Windows-x64-portable.zip \
    FashionablyQuick-Windows-arm64-setup.exe FashionablyQuick-Windows-arm64-portable.zip \
    FashionablyQuick-macOS.dmg FashionablyQuick-macOS.app.tar.gz \
    FashionablyQuick-Linux-x86_64.AppImage FashionablyQuick-Linux-x86_64.AppImage.zsync \
    FashionablyQuick-Linux-x86_64.deb \
    FashionablyQuick-Linux-x86_64.rpm FashionablyQuick-Linux-x86_64.tar.gz \
    FashionablyQuick-Linux-aarch64.AppImage FashionablyQuick-Linux-aarch64.AppImage.zsync \
    FashionablyQuick-Linux-aarch64.deb \
    FashionablyQuick-Linux-aarch64.rpm FashionablyQuick-Linux-aarch64.tar.gz \
    FashionablyQuick.apk \
    FashionablyQuick-Web.zip \
    install.sh install.ps1
  # iOS ships from 0.3.0.
  if (( major > 0 || minor >= 3 )); then
    printf '%s\n' FashionablyQuick-iOS.ipa FashionablyQuick-iOS-Xcode.zip altstore-source.json
  fi
  # Release metadata and signatures, added by the release workflow.
  printf '%s\n' latest.json BINARIES.sha256 FashionablyQuick-SBOM.spdx.json SHA256SUMS SHA256SUMS.asc \
    release-key.asc
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  set -euo pipefail
  [[ $# -eq 1 && "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]] || { echo "Usage: $0 VERSION" >&2; exit 2; }
  expected_assets "$1"
fi
