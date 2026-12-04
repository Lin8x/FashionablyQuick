#!/usr/bin/env bash
# Ships a release in one step: checks, version bump, changelog, signed commit and tag, push, then
# waits for the release workflow to publish every expected file (scripts/release-assets.sh).
#
#   ./scripts/release.sh 0.2.0 [--dry]
#   ./scripts/release.sh patch|minor|major [--dry]
#
# Run it on your own machine, on an up-to-date main with a clean tree: the tag is signed with your
# git signing key. --dry runs every check and shows what would happen without changing anything.
# The release keys come from scripts/keys.sh (run once by the maintainer); until they're published
# only --dry works. The release workflow (.github/workflows/release.yml) builds, signs and
# publishes everything when the tag arrives.
. "$(dirname "$0")/_lib.sh"
. scripts/release-assets.sh
want=""; dry=0
for arg in "$@"; do
  case "$arg" in
    --dry) dry=1 ;;
    -h|--help) usage; exit 0 ;;
    *) want="$arg" ;;
  esac
done
[[ -n "$want" ]] || die "Usage: release.sh VERSION|patch|minor|major [--dry]"

cur="$(version)"; core="${cur%%[-+]*}"
IFS=. read -r ma mi pa <<<"$core"
case "$want" in
  # A pre-release like 0.2.0-dev releases as 0.2.0 on "patch".
  patch) [[ "$cur" == "$core" ]] && new="$ma.$mi.$((pa + 1))" || new="$core" ;;
  minor) new="$ma.$((mi + 1)).0" ;;
  major) new="$((ma + 1)).0.0" ;;
  *) new="${want#v}" ;;
esac
[[ "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Not a release version: $new"
tag="v$new"
step "Releasing $tag (now $cur)"

problems=()
[[ "$(git rev-parse --abbrev-ref HEAD)" == main ]] || problems+=("not on main")
[[ -z "$(git status --porcelain)" ]] || problems+=("uncommitted changes")
git fetch --quiet --tags origin 2>/dev/null || problems+=("couldn't fetch origin")
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main 2>/dev/null)" ]] || problems+=("main differs from origin/main")
git rev-parse --verify --quiet "refs/tags/$tag" >/dev/null && problems+=("tag $tag already exists")
[[ -n "$(git config user.signingkey)" ]] || problems+=("no git signing key (git config user.signingkey)")
[[ -f .github/workflows/release.yml ]] || problems+=("no release workflow (.github/workflows/release.yml)")
[[ -s docs/release-key.fingerprint && -s docs/release-key.asc ]] || problems+=("no release key published yet: run ./scripts/keys.sh once")
have git-cliff || problems+=("git-cliff is needed for the changelog (cargo install git-cliff)")
have gh || problems+=("gh is needed to watch the release")
if (( ${#problems[@]} )); then
  for p in "${problems[@]}"; do warn "$p"; done
  (( dry )) || die "Fix the above first."
fi

./scripts/check.sh
step "Would publish $(expected_assets "$new" | wc -l | tr -d ' ') files:"
expected_assets "$new" | sed 's/^/    /'
if (( dry )); then ok "Dry run finished; nothing changed."; exit 0; fi

./scripts/version.sh "$new"
# The whole changelog, regenerated from the commits since the rebuild, with this release's heading.
run git-cliff v0.1.0-legacy.. --tag "$tag" -o CHANGELOG.md
git add Cargo.toml Cargo.lock CHANGELOG.md
run git commit -S -m "chore(release): $tag"
run git tag -s "$tag" -m "FashionablyQuick $new"
run git push origin main "$tag"

step "Waiting for the release workflow to publish every file"
for _ in $(seq 1 120); do
  names="$(gh release view "$tag" --repo "$REPO" --json assets --jq '.assets[].name' 2>/dev/null || true)"
  missing=0
  while read -r a; do grep -qxF "$a" <<<"$names" || missing=$((missing + 1)); done < <(expected_assets "$new")
  (( missing == 0 )) && { ok "$tag is published with every file"; break; }
  sleep 30
done
(( missing == 0 )) || warn "$missing file(s) still missing after an hour; check the release workflow."
./scripts/status.sh --no-fetch
