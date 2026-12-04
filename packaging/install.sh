#!/bin/sh
# FashionablyQuick installer for Linux and macOS: downloads a release for this user only, checks
# it against the signed SHA256SUMS, and installs it. Running it again updates in place.
#
#   curl -fsSLO https://github.com/Lin8x/FashionablyQuick/releases/latest/download/install.sh
#   sh install.sh                 # newest stable release
#   sh install.sh --version 0.2.1 # a specific release
#   sh install.sh --uninstall     # remove it (your closet stays unless you add --purge)
#
# Linux: the AppImage goes to ~/.local/bin/fashionablyquick with a menu entry and icon.
# macOS: FashionablyQuick.app goes to ~/Applications.
# Nothing needs root. Downloads are verified with GnuPG against the FashionablyQuick release key
# (fingerprint below) and with SHA-256; if either check fails, nothing is installed.
set -eu

REPO="Lin8x/FashionablyQuick"
APP_ID="io.github.lin8x.fashionablyquick"
# The release key's fingerprint. It's published with the first release (0.2.0); until then this
# script refuses to install, because it can't verify anything.
RELEASE_FINGERPRINT=""

VERSION=""
UNINSTALL=0
PURGE=0
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="${2:?--version needs a version}"; shift 2 ;;
    --uninstall) UNINSTALL=1; shift ;;
    --purge) PURGE=1; shift ;;
    -h | --help) sed -n '2,15p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done

say() { printf '%s\n' "$*"; }
die() { printf 'install.sh: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "this needs $1"; }

OS=$(uname -s)
ARCH=$(uname -m)
BIN="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
APPDIR="$HOME/Applications"

uninstall() {
  case "$OS" in
    Linux)
      rm -f "$BIN/fashionablyquick" "$DATA/applications/$APP_ID.desktop" "$DATA/icons/hicolor/512x512/apps/$APP_ID.png"
      command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true
      [ "$PURGE" = 1 ] && rm -rf "$DATA/$APP_ID" "${XDG_CONFIG_HOME:-$HOME/.config}/$APP_ID" "${XDG_CACHE_HOME:-$HOME/.cache}/$APP_ID"
      ;;
    Darwin)
      rm -rf "$APPDIR/FashionablyQuick.app"
      [ "$PURGE" = 1 ] && rm -rf "$HOME/Library/Application Support/$APP_ID" "$HOME/Library/Caches/$APP_ID"
      ;;
  esac
  if [ "$PURGE" = 1 ]; then
    say "FashionablyQuick and its data on this computer were removed. Its key stays in your keychain until you delete it there."
  else
    say "FashionablyQuick was removed. Your closet is still on this computer (add --purge to delete it)."
  fi
}

if [ "$UNINSTALL" = 1 ]; then
  uninstall
  exit 0
fi

need curl
need gpg
[ -n "$RELEASE_FINGERPRINT" ] || die "this script doesn't have the release key's fingerprint yet (it's published with the first release). Download from https://github.com/$REPO/releases and verify by hand."

if [ -z "$VERSION" ]; then
  VERSION=$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" | sed -n 's/.*"tag_name": *"v\{0,1\}\([^"]*\)".*/\1/p' | head -n1)
  [ -n "$VERSION" ] || die "couldn't find the latest release"
fi

case "$OS-$ARCH" in
  Linux-x86_64) ASSET="FashionablyQuick-Linux-x86_64.AppImage" ;;
  Linux-aarch64 | Linux-arm64) ASSET="FashionablyQuick-Linux-aarch64.AppImage" ;;
  Darwin-arm64 | Darwin-x86_64) ASSET="FashionablyQuick-macOS.dmg" ;;
  *) die "there's no download for $OS $ARCH; see https://github.com/$REPO/releases" ;;
esac

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT INT TERM
BASE="https://github.com/$REPO/releases/download/v$VERSION"
say "Downloading FashionablyQuick $VERSION..."
for f in SHA256SUMS SHA256SUMS.asc release-key.asc "$ASSET"; do
  curl -fsSL --proto '=https' --tlsv1.2 -o "$TMP/$f" "$BASE/$f" || die "couldn't download $f"
done

# Verify: the key must be the one whose fingerprint is in this script, it must have signed
# SHA256SUMS, and the download must match its line there.
export GNUPGHOME="$TMP/gnupg"
mkdir -m 700 "$GNUPGHOME"
gpg --batch --quiet --import "$TMP/release-key.asc" 2>/dev/null || die "couldn't read the release key"
gpg --batch --with-colons --fingerprint 2>/dev/null | grep -q "^fpr:*$RELEASE_FINGERPRINT:" ||
  die "the downloaded release key isn't the FashionablyQuick key ($RELEASE_FINGERPRINT); nothing was installed"
STATUS=$(gpg --batch --status-fd 1 --verify "$TMP/SHA256SUMS.asc" "$TMP/SHA256SUMS" 2>/dev/null || true)
printf '%s\n' "$STATUS" | grep -q "^\[GNUPG:\] VALIDSIG $RELEASE_FINGERPRINT " ||
  printf '%s\n' "$STATUS" | grep -q "^\[GNUPG:\] VALIDSIG .* $RELEASE_FINGERPRINT$" ||
  die "SHA256SUMS isn't signed by the release key; nothing was installed"
WANT=$(awk -v f="$ASSET" '$2 == f || $2 == "*"f {print $1}' "$TMP/SHA256SUMS")
[ -n "$WANT" ] || die "$ASSET isn't in the signed checksums"
if command -v sha256sum >/dev/null 2>&1; then GOT=$(sha256sum "$TMP/$ASSET" | cut -d' ' -f1); else GOT=$(shasum -a 256 "$TMP/$ASSET" | cut -d' ' -f1); fi
[ "$WANT" = "$GOT" ] || die "$ASSET doesn't match its signed checksum; nothing was installed"
say "Verified against the release key $RELEASE_FINGERPRINT."

case "$OS" in
  Linux)
    mkdir -p "$BIN" "$DATA/applications" "$DATA/icons/hicolor/512x512/apps"
    install -m 755 "$TMP/$ASSET" "$BIN/fashionablyquick.new"
    mv -f "$BIN/fashionablyquick.new" "$BIN/fashionablyquick"
    # The icon and menu entry come from inside the AppImage.
    (cd "$TMP" && "$BIN/fashionablyquick" --appimage-extract "*.png" >/dev/null 2>&1 || true)
    ICON=$(find "$TMP/squashfs-root" -maxdepth 1 -name '*.png' 2>/dev/null | head -n1)
    [ -n "$ICON" ] && cp "$ICON" "$DATA/icons/hicolor/512x512/apps/$APP_ID.png"
    cat >"$DATA/applications/$APP_ID.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=FashionablyQuick
Comment=Your closet and outfits, on your devices
Exec=$BIN/fashionablyquick %U
Icon=$APP_ID
Categories=Utility;
Terminal=false
EOF
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true
    case ":$PATH:" in *":$BIN:"*) ;; *) say "Add $BIN to your PATH to start it from a terminal." ;; esac
    say "Installed FashionablyQuick $VERSION. Open it from your app menu or run: fashionablyquick"
    ;;
  Darwin)
    mkdir -p "$APPDIR"
    MNT=$(hdiutil attach -nobrowse -readonly "$TMP/$ASSET" | awk -F'\t' 'END {print $NF}')
    rm -rf "$APPDIR/FashionablyQuick.app.new"
    ditto "$MNT/FashionablyQuick.app" "$APPDIR/FashionablyQuick.app.new"
    hdiutil detach -quiet "$MNT"
    rm -rf "$APPDIR/FashionablyQuick.app"
    mv "$APPDIR/FashionablyQuick.app.new" "$APPDIR/FashionablyQuick.app"
    say "Installed FashionablyQuick $VERSION in $APPDIR."
    ;;
esac
