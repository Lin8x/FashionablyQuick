#!/usr/bin/env bash
# Shows where FashionablyQuick stands, without changing anything: this checkout, main on GitHub,
# the latest release (and whether it has every expected file), open pull requests and the latest
# CI run on main. scripts/release.sh runs it at the end.
#
#   ./scripts/status.sh              fetch from GitHub first
#   ./scripts/status.sh --no-fetch   use what git already knows (works offline)
#
# GitHub details need jq, and come from the GitHub CLI (gh) when it's signed in, otherwise from
# the public API with curl (drafts are only visible with gh).
. "$(dirname "$0")/_lib.sh"
. scripts/release-assets.sh
fetch=1
for arg in "$@"; do
  case "$arg" in
    --no-fetch) fetch=0 ;;
    -h|--help) usage; exit 0 ;;
    *) die "Unknown option: $arg" ;;
  esac
done

api() {
  if have gh && gh auth status >/dev/null 2>&1; then gh api "repos/$REPO/$1" 2>/dev/null
  elif have curl && have jq; then curl -fsSL -H 'Accept: application/vnd.github+json' "https://api.github.com/repos/$REPO/$1" 2>/dev/null
  else return 1; fi
}
jqr() { jq -r "$1"; }

step "This checkout"
if (( fetch )); then git fetch --quiet --tags origin 2>/dev/null || warn "Couldn't fetch; showing what git last saw."; fi
echo "  branch     $(git rev-parse --abbrev-ref HEAD)"
echo "  version    $(version)"
echo "  commit     $(git log -1 --format='%h %s')"
echo "  last tag   $(git describe --tags --abbrev=0 2>/dev/null || echo none)"
dirty="$(git status --porcelain | wc -l | tr -d ' ')"
echo "  changes    $dirty uncommitted file(s)"
if git rev-parse --verify --quiet origin/main >/dev/null; then
  read -r ahead behind < <(git rev-list --left-right --count HEAD...origin/main)
  echo "  vs main    $ahead ahead, $behind behind"
  echo "  main       $(git log -1 --format='%h %s (%cr)' origin/main)"
fi

if ! have jq; then warn "Install jq to see releases, pull requests and CI."; exit 0; fi

step "Latest release"
if rel="$(api releases/latest)"; then
  tag="$(jqr .tag_name <<<"$rel")"
  echo "  $tag  $(jqr .published_at <<<"$rel")"
  mapfile -t have_assets < <(jqr '.assets[].name' <<<"$rel")
  missing=()
  while read -r a; do
    [[ " ${have_assets[*]} " == *" $a "* ]] || missing+=("$a")
  done < <(expected_assets "${tag#v}")
  if (( ${#missing[@]} )); then warn "missing ${#missing[@]} file(s): ${missing[*]}"; else ok "all $(expected_assets "${tag#v}" | wc -l | tr -d ' ') expected files are there"; fi
else
  echo "  none yet (the first release will be 0.2.0)"
fi
unreleased="$(git log --oneline "$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null || git rev-list --max-parents=0 HEAD)..origin/main" 2>/dev/null | wc -l | tr -d ' ')"
echo "  $unreleased commit(s) on main since the last release tag"

step "Pull requests and CI"
if prs="$(api 'pulls?state=open&per_page=50')"; then echo "  $(jqr 'length' <<<"$prs") open pull request(s)"; fi
if runs="$(api 'actions/workflows/ci.yml/runs?branch=main&per_page=1')"; then
  echo "  CI on main: $(jqr '.workflow_runs[0] | "\(.conclusion // .status) \(.head_sha[0:7]) \(.created_at)"' <<<"$runs" 2>/dev/null || echo 'no runs yet')"
fi
