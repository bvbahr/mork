#!/usr/bin/env bash
# The UI host's own tests for a variant: `ui-test.sh [linux|asan|windows]`. They hold the host to the
# hostile scripts of client/tests/ui, check the base mod's every screen, and refuse every global
# Luau's builtins name; under ASan they also count what the UI allocates once started, which must be
# nothing. Last they draw every base screen at the largest text in a draw heap of exactly its floor,
# and say how much of it the drawing took, beside the summary. Windows runs under wine.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
variant=${1:-linux}
cd "$here"

runner=$(variant_runner "$variant")
binary=$(variant_dir "$variant")/ui-test
[ "$variant" != windows ] || binary=$binary.exe
log=$run_dir/ui-test-$variant.log
mkdir -p "$run_dir"
# shellcheck disable=SC2086 # the runner is a command line or empty
timeout 60 $runner "$binary" "$(content_dir base)" "$(content_dir crosshair-off)" "$(content_dir crosshair-shape)" \
    "$(content_dir window-colours)" "$(dep_dir luau)/Compiler/src/Builtins.cpp" client/tests/ui/*.luau > "$log" 2>&1 \
    || { echo "FAIL: the UI tests ($variant):" >&2; grep -v '^case .*: ok' "$log" >&2; exit 1; }
tr -d '\r' < "$log" | grep '^draw heap at its floor' || true
tr -d '\r' < "$log" | tail -n 1
