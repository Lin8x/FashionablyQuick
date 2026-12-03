#!/usr/bin/env bash
# Checks formatting and common mistakes without changing anything: cargo fmt --check, clippy with
# warnings as errors, bash syntax, shellcheck (when installed), and that every workflow and
# Dependabot file is valid YAML (when python3 is available).
#
#   ./scripts/lint.sh
. "$(dirname "$0")/_lib.sh"
[[ "${1:-}" =~ ^(-h|--help)$ ]] && { usage; exit 0; }
run cargo fmt --all --check
run cargo clippy "${WORKSPACE[@]}" --all-targets --locked -- -D warnings
step "bash -n scripts"
for f in scripts/*.sh tests/scripts/*.sh; do bash -n "$f"; done
if have shellcheck; then
  run shellcheck -x -S warning scripts/*.sh tests/scripts/*.sh
elif [[ -n "${CI:-}" ]]; then
  die "shellcheck is required in CI"
else
  warn "shellcheck not installed; skipped"
fi
if have python3 && python3 -c 'import yaml' 2>/dev/null; then
  step "YAML"
  python3 -c 'import sys,yaml; [yaml.safe_load(open(f)) for f in sys.argv[1:]]' .github/*.yml .github/workflows/*.yml .github/ISSUE_TEMPLATE/*.yml
fi
ok "Lint passed"
