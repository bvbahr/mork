#!/bin/sh
# The suite: Rust unit and scenario tests, the UI mods' type check, then the C client against a
# real server and the UI host on its hostile scripts, plain and under ASan+UBSan. MORK_WINE=1 adds
# the Windows build under wine, which needs wine installed. Everything is built first, outside the
# time budget. Which steps the budget holds depends on where the suite runs:
# - Off CI, every step that runs is held to TEST_BUDGET_SECONDS. The suite's time is judged on rob1,
#   the reference machine: at each overarching review and each milestone measure, the lead runs
#   `mise run test` there under `flock -s /home/agent1/scratch/mork/rob1.lock`.
# - On CI (MORK_CI=1, which ci.yml sets), every step but the drawn ones is held to
#   CI_TEST_BUDGET_SECONDS. A shared runner's speed swings the software-drawn steps most, by half a
#   minute, and a budget that trips on that blocks merges without saying anything about the suite.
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
drawn_step "window without assets" scripts/window-smoke.sh
drawn_step "window ui" scripts/window-ui.sh
step "client asan" scripts/client-test.sh asan
step "ui asan" scripts/ui-test.sh asan
[ "${MORK_WINE:-0}" != 1 ] || step "client windows" scripts/client-test.sh windows
[ "${MORK_WINE:-0}" != 1 ] || step "ui windows" scripts/ui-test.sh windows

whole_budget=${TEST_BUDGET_SECONDS:?TEST_BUDGET_SECONDS is set in mise.toml}
if [ "${MORK_CI:-0}" = 1 ]; then
    echo "the suite took $budget_spent s of the $whole_budget s it is held to on rob1"
    budget_hold "the suite but its drawn steps" "$budget_spent_undrawn" \
        "${CI_TEST_BUDGET_SECONDS:?CI_TEST_BUDGET_SECONDS is set in mise.toml}"
else
    budget_finish "the suite" "$whole_budget"
fi
