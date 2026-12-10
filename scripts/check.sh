#!/usr/bin/env bash
# The pre-commit check: formatting and static analysis for Rust, C, shell and the CI workflow, and
# the wall check of test code (wall-check.sh).
# Runs no tests. Fails if it takes longer than CHECK_BUDGET_SECONDS.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
cd "$here"

step "rust format" cargo fmt --all --check
step "rust clippy" cargo clippy --workspace --all-targets --quiet -- -D warnings
# The C client's library as build.sh builds it, alone: its counting allocator, which no workspace
# target installs, as it would clash with theirs, and none of the test builds' features.
step "rust clippy, the client's library" cargo clippy -p mork-capi --lib --features heap-counts --quiet -- -D warnings
step "c analysis" scripts/lint-c.sh
step "shell analysis" scripts/lint-shell.sh
step "actionlint" jactionlint
step "wall check" scripts/wall-check.sh

budget_finish check "${CHECK_BUDGET_SECONDS:?CHECK_BUDGET_SECONDS is set in mise.toml}"
