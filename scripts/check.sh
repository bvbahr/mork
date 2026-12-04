#!/bin/sh
# The pre-commit check: formatting and static analysis for Rust, C, shell and the CI workflow.
# Runs no tests. Fails if it takes longer than CHECK_BUDGET_SECONDS.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
cd "$here"

step "rust format" cargo fmt --all --check
step "rust clippy" cargo clippy --workspace --all-targets --quiet -- -D warnings
step "c analysis" scripts/lint-c.sh
# The executable files are the scripts and tasks; the sourced libraries are followed from them.
step "shellcheck" find scripts mise-tasks .githooks -type f -perm -u+x -exec shellcheck -x --source-path=SCRIPTDIR {} +
step "actionlint" jactionlint

budget_finish check "${CHECK_BUDGET_SECONDS:?CHECK_BUDGET_SECONDS is set in mise.toml}"
