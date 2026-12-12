#!/usr/bin/env bash
# The pre-commit check: formatting and static analysis for Rust, C, shell, the CI workflow, the
# TypeScript content and the JavaScript that remains (evaluator, fixtures), and the wall check of
# test code (wall-check.sh).
# Runs no tests. Fails if it takes longer than CHECK_BUDGET_SECONDS.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
cd "$here"

# Standing negative check on content/tsconfig.json: tsc must emit exactly the two missing-name
# diagnostics for `process` and `fetch`, with no other errors, so neither a regression of `types`
# or `lib` nor a broken fixture can pass unseen.
check_impure_content() {
    local out line count=0 saw_process=0 saw_fetch=0
    if out=$(tsc -p tools/content/impure 2>&1); then
        echo "check: tools/content/impure unexpectedly passed typecheck" >&2
        return 1
    fi
    while IFS= read -r line; do
        [ -z "$line" ] && continue
        count=$((count + 1))
        if grep -Fq "error TS2591: Cannot find name 'process'" <<< "$line" \
            || grep -Fq "error TS2304: Cannot find name 'process'" <<< "$line"; then
            saw_process=$((saw_process + 1))
        elif grep -Fq "error TS2304: Cannot find name 'fetch'" <<< "$line"; then
            saw_fetch=$((saw_fetch + 1))
        else
            echo "check: tools/content/impure produced an unexpected diagnostic:" >&2
            echo "$out" >&2
            return 1
        fi
    done <<< "$out"
    if [ "$count" -ne 2 ] || [ "$saw_process" -ne 1 ] || [ "$saw_fetch" -ne 1 ]; then
        echo "check: tools/content/impure did not produce exactly the two missing-name diagnostics:" >&2
        echo "$out" >&2
        return 1
    fi
}

# JavaScript typecheck (checkJs, strict) of the content evaluator and the fixture generator, using
# mise's pinned @types/node.
check_js() {
    local types_base types_root
    types_base=$(mise where npm:@types/node)
    if [ -d "$types_base/node_modules/@types" ]; then
        types_root="$types_base/node_modules/@types"
    else
        types_root="$types_base/lib/node_modules/@types"
    fi
    tsc -p tools/content --typeRoots "$types_root"
    tsc -p tools/fixtures --typeRoots "$types_root"
}

step "rust format" cargo fmt --all --check
step "rust clippy" cargo clippy --workspace --all-targets --quiet -- -D warnings
# The C client's library as build.sh builds it, alone: its counting allocator, which no workspace
# target installs, as it would clash with theirs, and none of the test builds' features.
step "rust clippy, the client's library" cargo clippy -p mork-capi --lib --features heap-counts --quiet -- -D warnings
step "c analysis" scripts/lint-c.sh
step "shell analysis" scripts/lint-shell.sh
step "actionlint" jactionlint
step "wall check" scripts/wall-check.sh
step "content typecheck" tsc -p content
step "impure content refused" check_impure_content
step "javascript typecheck" check_js

budget_finish check "${CHECK_BUDGET_SECONDS:?CHECK_BUDGET_SECONDS is set in mise.toml}"
