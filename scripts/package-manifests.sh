#!/usr/bin/env bash
# Fills the package manifests in packaging/ for a release: versions, dates and the SHA-256 of
# each download from the release's SHA256SUMS (verify its signature first).
#
#   ./scripts/package-manifests.sh VERSION SHA256SUMS [OUT]   (OUT defaults to dist/manifests)
#
# Placeholders: @VERSION@, @VERSION_PKG@ (dashes as dots/underscores for RPM and pacman),
# @VERSION_CODE@ (Android), @DATE@, @DATE_RPM@, @SHA256:<file>@ and @SHA256UPPER:<file>@.
# Fails if a placeholder is left or a file isn't in SHA256SUMS. release.sh runs it in phase 5;
# nothing here submits anything anywhere.
. "$(dirname "$0")/_lib.sh"
[[ "${1:-}" =~ ^(-h|--help)$ ]] && { usage; exit 0; }
VERSION="${1:?usage: package-manifests.sh VERSION SHA256SUMS [OUT]}"
SUMS="${2:?usage: package-manifests.sh VERSION SHA256SUMS [OUT]}"
OUT="${3:-dist/manifests}"
[[ -f "$SUMS" ]] || die "no such file: $SUMS"

# 0.2.0 → 0.2.0; 0.3.0-beta.1 → 0.3.0~beta.1 (sorts before 0.3.0 in RPM and pacman)
VERSION_PKG="${VERSION/-/\~}"
IFS=. read -r MA MI PA <<<"${VERSION%%-*}"
VERSION_CODE=$((MA * 1000000 + MI * 1000 + PA))
DATE=$(date -u +%Y-%m-%d)
DATE_RPM=$(LC_ALL=C date -u "+%a %b %d %Y")

mkdir -p "$OUT"
find packaging -type f ! -name 'install.*' ! -name README.md | while read -r f; do
  dest="$OUT/${f#packaging/}"
  mkdir -p "$(dirname "$dest")"
  awk -v ver="$VERSION" -v pkg="$VERSION_PKG" -v code="$VERSION_CODE" -v date="$DATE" -v daterpm="$DATE_RPM" -v sums="$SUMS" '
    BEGIN { while ((getline line < sums) > 0) { split(line, p, /[ \t]+\*?/); hash[p[2]] = tolower(p[1]) } }
    {
      gsub(/@VERSION_PKG@/, pkg); gsub(/@VERSION_CODE@/, code); gsub(/@DATE_RPM@/, daterpm); gsub(/@DATE@/, date)
      gsub(/@VERSION@/, ver)
      while (match($0, /@SHA256(UPPER)?:[^@]+@/)) {
        tok = substr($0, RSTART, RLENGTH); name = tok; sub(/^@SHA256(UPPER)?:/, "", name); sub(/@$/, "", name)
        if (!(name in hash)) { print "missing from SHA256SUMS: " name > "/dev/stderr"; exit 3 }
        h = hash[name]; if (tok ~ /^@SHA256UPPER:/) h = toupper(h)
        $0 = substr($0, 1, RSTART - 1) h substr($0, RSTART + RLENGTH)
      }
      print
    }' "$f" >"$dest" || die "couldn't fill $f"
  if grep -n '@[A-Z0-9_]*[:@]' "$dest" | grep -v '^.*@\(lin8x\|anthropic\)' | grep -q .; then
    die "a placeholder is left in $dest"
  fi
done
ok "manifests for $VERSION in $OUT"
