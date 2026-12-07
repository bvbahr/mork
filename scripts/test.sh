#!/bin/sh
# The suite: Rust unit and scenario tests, the UI mods' type check, then the C client against a
# real server and the UI host on its hostile scripts, plain and under ASan+UBSan. MORK_WINE=1 adds
# the Windows build under wine, which needs wine installed. Everything is built first, outside the
# time budget; the steps that run are held to TEST_BUDGET_SECONDS.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
cd "$here"

prepare "content" scripts/content.sh
prepare "actor fixtures" scripts/fixtures.sh
prepare "unpack assets" cargo run --quiet --release -p mork-assets -- unpack "$(content_dir base)" "$assets_dir"
prepare "build rust tests" cargo nextest run --workspace --cargo-quiet --no-run
prepare "build linux" scripts/build.sh linux
prepare "build asan" scripts/build.sh asan
[ "${MORK_WINE:-0}" != 1 ] || prepare "build windows" scripts/build.sh windows
prepare "build ui analyzer" scripts/ui-analyze.sh build

step "stamp enforcement" scripts/stamp-test.sh
# The measurements of the Rust tests carry a stamp too, in the folder of the suite's runs.
mkdir -p "$run_dir"
scripts/stamp.sh begin "$run_dir/rust-tests.stamp" test $$
step "rust tests" cargo nextest run --workspace --cargo-quiet
scripts/stamp.sh end "$run_dir/rust-tests.stamp" $$ headless
step "client linux" scripts/client-test.sh linux
step "ui analyze" scripts/ui-analyze.sh
step "ui linux" scripts/ui-test.sh linux
step "window without assets" scripts/window-smoke.sh
step "window ui" scripts/window-ui.sh
step "client asan" scripts/client-test.sh asan
step "ui asan" scripts/ui-test.sh asan
[ "${MORK_WINE:-0}" != 1 ] || step "client windows" scripts/client-test.sh windows
[ "${MORK_WINE:-0}" != 1 ] || step "ui windows" scripts/ui-test.sh windows

budget_finish "the suite" "${TEST_BUDGET_SECONDS:?TEST_BUDGET_SECONDS is set in mise.toml}"
