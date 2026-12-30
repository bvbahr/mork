#!/usr/bin/env bash
# The pre-commit check: formatting and per-commit lints for Rust, the CI workflow, the wall check
# of test code (wall-check.sh), TypeScript content, the JavaScript that remains (evaluator,
# fixtures), and the cheap C and shell rules. Whole-tree C and shell analysis runs in analysis.sh.
# Runs no tests, and fails if its counted steps take longer than CHECK_BUDGET_SECONDS. The steps run
# at once, and `check.sh <step>` is one that is written here alone, as budget.sh's steps_at_once takes
# programs and no shell functions, and no `--` among a program's own arguments.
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
    tsc -p tools/plants --typeRoots "$types_root"
    tsc -p tools/figures --typeRoots "$types_root"
    tsc -p tools/light --typeRoots "$types_root"
}

# Shared package/target/feature selections for cargo check (in prepare when cold) and cargo clippy,
# so the two cannot drift. Cargo locks a target folder for a whole run, so the library's selection has one
# of its own, or the two would wait for each other.
library_dir=$cargo_dir/client-library
rust_lib_selection=(-p mork-capi --lib --features heap-counts --target-dir "$library_dir")
rust_ws_selection=(--workspace --all-targets)

# Whether third-party check artifacts are absent from a target folder: rust_deps_cold <folder>. A
# check-mode unit leaves a non-empty .rmeta without a matching .rlib, whereas cargo build and nextest
# leave both, so a check-only libtokio-*.rmeta means that the folder's selection is warm. Fires on an
# empty folder (fresh clone, cache eviction, runner-image toolchain rollout) or one populated only by
# build or test; does not fire on an incremental Cargo.lock change, where prior check-only artifacts
# remain and only the diff checks inside the budget.
rust_deps_cold() {
    local f
    for f in "$1"/debug/deps/libtokio-*.rmeta; do
        [ -s "$f" ] || continue
        [ -e "${f%.rmeta}.rlib" ] || return 1
    done
    return 0
}

# Warm third-party check artifacts outside the timed budget when cold (D-SC4FSQVV67QKFLLA). Clippy
# reuses cargo check's dependency artifacts but never its workspace artifacts (clippy-driver is
# hashed into workspace units only), so every workspace crate still runs clippy inside the budget.
check_rust_deps() {
    cargo check "${rust_lib_selection[@]}" --quiet
    cargo check "${rust_ws_selection[@]}" --quiet
    if rust_deps_cold "$library_dir" || rust_deps_cold "$cargo_dir"; then
        echo "check: rust_deps_cold stayed true after check_rust_deps; update rust_deps_cold" >&2
        return 1
    fi
}

# The C client's library as build.sh builds it, alone: its counting allocator, which no workspace
# target installs, as it would clash with theirs, and none of the test builds' features.
clippy_library() { cargo clippy "${rust_lib_selection[@]}" --quiet -- -D warnings; }
clippy_workspace() { cargo clippy "${rust_ws_selection[@]}" --quiet -- -D warnings; }

case ${1:-} in
    "") ;;
    clippy-library) clippy_library; exit ;;
    clippy-workspace) clippy_workspace; exit ;;
    impure-content) check_impure_content; exit ;;
    javascript) check_js; exit ;;
    *) echo "check: unknown step: $1" >&2; exit 2 ;;
esac

# Cold third-party fetches are network setup, not lint work (D-SC4FSQVV67QKFLLA).
prepare "third-party sources" scripts/deps.sh
if rust_deps_cold "$library_dir" || rust_deps_cold "$cargo_dir"; then
    prepare "rust dependencies" check_rust_deps
fi

trap steps_end EXIT
trap 'steps_end; exit 129' HUP
trap 'steps_end; exit 130' INT
trap 'steps_end; exit 143' TERM

steps_at_once \
    "rust format" cargo fmt --all --check -- \
    "rust clippy, the client's library" scripts/check.sh clippy-library -- \
    "rust clippy" scripts/check.sh clippy-workspace -- \
    "actionlint" jactionlint -- \
    "wall check" scripts/wall-check.sh -- \
    "content typecheck" tsc -p content -- \
    "art typecheck" tsc -p art -- \
    "impure content refused" scripts/check.sh impure-content -- \
    "javascript typecheck" scripts/check.sh javascript -- \
    "c rules" scripts/lint-c.sh rules -- \
    "shell rules" scripts/lint-shell.sh rules

budget_finish check "${CHECK_BUDGET_SECONDS:?CHECK_BUDGET_SECONDS is set in mise.toml}"
