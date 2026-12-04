#!/bin/sh
# The suite: Rust unit and scenario tests, then the C client against a real server, plain and under
# ASan+UBSan. MORK_WINE=1 adds the Windows build under wine, which needs wine installed.
# Everything is built first, outside the time budget; the steps that run are held to
# TEST_BUDGET_SECONDS.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
cd "$here"

prepare "build rust tests" cargo test --workspace --quiet --no-run
prepare "build linux" scripts/build.sh linux
prepare "build asan" scripts/build.sh asan
[ "${MORK_WINE:-0}" != 1 ] || prepare "build windows" scripts/build.sh windows

step "rust tests" cargo test --workspace --quiet
step "client linux" scripts/client-test.sh linux
step "client asan" scripts/client-test.sh asan
[ "${MORK_WINE:-0}" != 1 ] || step "client windows" scripts/client-test.sh windows

budget_finish "the suite" "${TEST_BUDGET_SECONDS:?TEST_BUDGET_SECONDS is set in mise.toml}"
