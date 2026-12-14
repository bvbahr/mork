#!/usr/bin/env bash
# The pre-commit check: formatting and static analysis for Rust, C, shell, the CI workflow, the
# TypeScript content and the JavaScript that remains (evaluator, fixtures), and the wall check of
# test code (wall-check.sh).
# Runs no tests. Its lints run side by side, and it fails if they take longer than CHECK_BUDGET_SECONDS.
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

# Shared package/target/feature selections for cargo check (in prepare when cold) and cargo clippy
# (in lane_rust), so the two cannot drift.
rust_lib_selection=(-p mork-capi --lib --features heap-counts)
rust_ws_selection=(--workspace --all-targets)

# Whether third-party check artifacts are absent from $cargo_dir. A check-mode unit leaves a
# non-empty .rmeta without a matching .rlib, whereas cargo build and nextest leave both; the two
# selections compile tokio under distinct feature sets, so two check-only libtokio-*.rmeta files
# mean both selections are warm. Fires on an empty target folder (fresh clone, cache eviction,
# runner-image toolchain rollout) or one populated only by build or test; does not fire on an
# incremental Cargo.lock change, where prior check-only artifacts remain and only the diff checks
# inside the budget.
rust_deps_cold() {
    local deps_dir="$cargo_dir/debug/deps" count=0 f
    [ -d "$deps_dir" ] || return 0
    for f in "$deps_dir"/libtokio-*.rmeta; do
        [ -s "$f" ] || continue
        [ ! -e "${f%.rmeta}.rlib" ] || continue
        count=$((count + 1))
        [ "$count" -lt 2 ] || return 1
    done
    return 0
}

# Warm third-party check artifacts outside the timed budget when cold (D-SC4FSQVV67QKFLLA). Clippy
# reuses cargo check's dependency artifacts but never its workspace artifacts (clippy-driver is
# hashed into workspace units only), so every workspace crate still runs clippy inside lane_rust.
check_rust_deps() {
    cargo check "${rust_lib_selection[@]}" --quiet
    cargo check "${rust_ws_selection[@]}" --quiet
    if rust_deps_cold; then
        echo "check: rust_deps_cold stayed true after check_rust_deps; update rust_deps_cold" >&2
        return 1
    fi
}

# Cold third-party fetches are network setup, not lint work (D-SC4FSQVV67QKFLLA).
prepare "third-party sources" scripts/deps.sh
if rust_deps_cold; then
    prepare "rust dependencies" check_rust_deps
fi

# The lanes of the check, which run side by side (budget.sh's together): two lanes so a 4-core
# runner stays busy without heavy oversubscription. The Rust lane runs the single-core client
# library clippy first while C analysis fills the rest, then workspace clippy and the short checks
# beside shell analysis.
lane_rust() {
    step "rust format" cargo fmt --all --check
    # The C client's library as build.sh builds it, alone: its counting allocator, which no workspace
    # target installs, as it would clash with theirs, and none of the test builds' features.
    step "rust clippy, the client's library" cargo clippy "${rust_lib_selection[@]}" --quiet -- -D warnings
    step "rust clippy" cargo clippy "${rust_ws_selection[@]}" --quiet -- -D warnings
    step "actionlint" jactionlint
    step "wall check" scripts/wall-check.sh
    step "content typecheck" tsc -p content
    step "impure content refused" check_impure_content
    step "javascript typecheck" check_js
}
lane_other() {
    step "c analysis" scripts/lint-c.sh
    step "shell analysis" scripts/lint-shell.sh
}
together "lints" lane_rust lane_other

budget_finish check "${CHECK_BUDGET_SECONDS:?CHECK_BUDGET_SECONDS is set in mise.toml}"
