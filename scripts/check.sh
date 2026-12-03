#!/usr/bin/env bash
# Everything CI checks, in the same order: lint, tests, build. Run it before a pull request.
#
#   ./scripts/check.sh
. "$(dirname "$0")/_lib.sh"
[[ "${1:-}" =~ ^(-h|--help)$ ]] && { usage; exit 0; }
./scripts/lint.sh
./scripts/test.sh
./scripts/build.sh core
ok "Everything CI checks passed"
