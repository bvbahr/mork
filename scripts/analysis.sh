#!/usr/bin/env bash
# Whole-tree static analysis for C (clang-tidy with clang-analyzer-*, gcc -fanalyzer) and shell
# (shellcheck -x), run in CI between check and test and available locally on demand. Fails if its
# counted steps take longer than ANALYSIS_BUDGET_SECONDS.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
cd "$here"

prepare "third-party sources" scripts/deps.sh
prepare "core header" scripts/header.sh
step "c analysis" scripts/lint-c.sh analysis
step "shell analysis" scripts/lint-shell.sh analysis

budget_finish analysis "${ANALYSIS_BUDGET_SECONDS:?ANALYSIS_BUDGET_SECONDS is set in mise.toml}"
