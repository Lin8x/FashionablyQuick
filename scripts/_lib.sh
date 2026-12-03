#!/usr/bin/env bash
# Shared helpers for the dev scripts. Sourced, not run.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
if [[ -t 1 && -z "${NO_COLOR:-}" ]]; then
  B=$'\e[1m'; D=$'\e[2m'; R=$'\e[31m'; G=$'\e[32m'; Y=$'\e[33m'; C=$'\e[34m'; N=$'\e[0m'
else
  B=; D=; R=; G=; Y=; C=; N=
fi
export B D R G Y C N
REPO="Lin8x/FashionablyQuick"
export REPO
step() { echo "${C}›${N} ${B}$*${N}"; }
ok()   { echo "${G}✓${N} $*"; }
warn() { echo "${Y}•${N} $*"; }
die()  { echo "${R}✗${N} $*" >&2; exit 1; }
run()  { echo "${D}\$ $*${N}"; "$@"; }
have() { command -v "$1" >/dev/null 2>&1; }
# Prints the comment block at the top of the calling script (its usage text).
usage() { awk 'NR == 1 { next } !/^#/ { exit } { sub(/^# ?/, ""); print }' "$0"; }
# The app version: [workspace.package] version in Cargo.toml.
version() { awk -F'"' '/^\[/ { in_pkg = ($0 == "[workspace.package]") } in_pkg && /^version = / { print $2; exit }' Cargo.toml; }
# Phases of the rebuild that haven't landed yet say so instead of pretending.
not_yet() { die "$1 arrives in phase $2 of the rebuild; see README.md."; }
