#!/usr/bin/env bash
# The client's tests that need no display and no server for a variant: `unit-test.sh
# [linux|asan|windows]` (client/src/unit_test.h). Windows runs under wine.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
variant=${1:-linux}
cd "$here"

runner=$(variant_runner "$variant")
binary=$(variant_dir "$variant")/unit-test
[ "$variant" != windows ] || binary=$binary.exe
log=$run_dir/unit-test-$variant.log
mkdir -p "$run_dir"
# shellcheck disable=SC2086 # the runner is a command line or empty
timeout 60 $runner "$binary" > "$log" 2>&1 \
    || { echo "FAIL: the unit tests ($variant):" >&2; cat "$log" >&2; exit 1; }
tr -d '\r' < "$log" | tail -n 1
