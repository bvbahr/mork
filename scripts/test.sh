#!/bin/sh
# The suite: Rust unit and scenario tests, then the C client against a real server, plain and under
# ASan+UBSan. MORK_WINE=1 adds the Windows build under wine, which needs wine installed.
# Fails if it takes longer than TEST_BUDGET_SECONDS.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
cd "$here"

step "rust tests" cargo test --workspace --quiet
step "build linux" scripts/build.sh linux
step "client linux" scripts/client-test.sh linux
step "build asan" scripts/build.sh asan
step "client asan" scripts/client-test.sh asan
if [ "${MORK_WINE:-0}" = 1 ]; then
    step "build windows" scripts/build.sh windows
    step "client windows" scripts/client-test.sh windows
fi

budget_finish "the suite" "${TEST_BUDGET_SECONDS:?TEST_BUDGET_SECONDS is set in mise.toml}"
