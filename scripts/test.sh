#!/bin/sh
# The suite: Rust unit and scenario tests, the UI mods' type check, then the C client against a
# real server and the UI host on its hostile scripts, plain and under ASan+UBSan. MORK_WINE=1 adds
# the Windows build under wine, which needs wine installed. Everything is built first, outside the
# time budget. Which steps the budget holds depends on where the suite runs:
# - Off CI, the run carries a stamp, and only a measured run has its time judged against
#   TEST_BUDGET_SECONDS (D-4DCUEZRCVRYPM5K4). The suite's time is judged on rob1, the reference
#   machine: at each overarching review and each milestone measure, the lead runs
#   `flock -x <the file MORK_MEASURE_LOCK names> mise run test` there. MORK_MEASURE_LOCK names the
#   file every measured run on the host holds exclusively; it comes from the host's own mise config,
#   which `mise run` provides, so no repo file names it. The suite checks that it runs under that
#   lock and does not take it itself: the caller holds it around every measured run on the host,
#   deploy's too, and a second request from inside would wait on the caller's forever.
#   - A run that did not hold the lock exclusively is not measured: one line says its time is not
#     judged and how to have it judged, and its tests decide its exit, 0 or 1.
#   - A measured run whose stamp holds, names powersave and shows other processes at most at
#     TEST_OTHERS_PERCENT of the machine's CPU passes or fails on its time. One that misses any is
#     void, neither pass nor fail: it says so on its own line and exits with status 3 (budget.sh's
#     budget_void), to be run again.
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

mkdir -p "$run_dir"
# Off CI the whole run carries a stamp, which judges whether its time counts.
suite_stamp=$run_dir/suite.stamp
[ "${MORK_CI:-0}" = 1 ] || scripts/stamp.sh begin "$suite_stamp" suite $$
step "stamp enforcement" scripts/stamp-test.sh
# The measurements of the Rust tests carry a stamp too, in the folder of the suite's runs.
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
    # Its windows were drawn by the software rasteriser under a virtual X server. A stamp refused
    # for an unknown CPU governor is the machine's doing, which budget_judge weighs; any other
    # failure to end it is the suite's own, and fails it.
    if ! scripts/stamp.sh end "$suite_stamp" $$ draws "$run_dir/window-smoke-client.log" "$xvfb_render_path"; then
        case $(scripts/stamp.sh part "$suite_stamp" governor) in
            unknown*) ;;
            *) echo "the suite could not end its stamp" >&2; exit 1 ;;
        esac
    fi
    budget_judge "the suite" "$whole_budget" "$suite_stamp" \
        "${TEST_OTHERS_PERCENT:?TEST_OTHERS_PERCENT is set in mise.toml}" "${MORK_MEASURE_LOCK:-}"
fi
