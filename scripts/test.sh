#!/bin/sh
# The suite: the steps below, each named where it runs. MORK_WINE=1 adds the Windows build under
# wine, which needs wine installed. Everything is built first, outside the time budget. Which steps
# the budget holds depends on where the suite runs:
# - Off CI, the run carries a stamp, and only a measured run has its time judged against
#   TEST_BUDGET_SECONDS (D-4DCUEZRCVRYPM5K4). The suite's time is judged on the build host, where
#   the cycle it keeps lean runs (AGENTS.md, Drive): at each overarching review and each milestone
#   measure, the lead runs `flock -x <the file MORK_MEASURE_LOCK names> mise run test` there.
#   MORK_MEASURE_LOCK names the file every measured run on the host holds exclusively, and every
#   build shared; it comes from the host's own mise config, which `mise run` provides, so no repo
#   file names it. The suite checks that it runs under that lock and does not take it itself: the
#   caller holds it around the run, and a second request from inside would wait on the caller's
#   forever.
#   - A run that did not hold the lock exclusively is not measured: its tests decide its exit, and
#     one that passed says on one line that its time is not judged and how to have it judged.
#   - A measured run on a governor other than powersave is void at once. Any other waits, after
#     the builds, until other processes use at most TEST_OTHERS_PERCENT of the machine's CPU, for
#     at most TEST_QUIET_WAIT_SECONDS; only then does it start. It holds the lock through the wait,
#     so deploys and builds that take the lock shared queue behind it for up to that long. It is
#     judged on any exit but one by a signal, which is not judged: one whose stamp holds, names
#     powersave and shows other processes at most at TEST_OTHERS_PERCENT during it fails as its
#     tests did, saying its failure counts, or passes or fails on its time. One that misses any, or
#     whose host was not quiet within the wait, is void, neither pass nor fail, a failed one too,
#     whose failure is then not judged: it says so on its own line and exits with status 3
#     (budget.sh's budget_void), to be run again.
# - On CI (MORK_CI=1, which ci.yml sets), every step but the drawn ones is held to
#   CI_TEST_BUDGET_SECONDS. A shared runner's speed swings the software-drawn steps most, by half a
#   minute, and a budget that trips on that blocks merges without saying anything about the suite.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
cd "$here"

prepare "content" scripts/content.sh
# The fixtures' doll cases read the unpacked release.
prepare "unpack assets" cargo run --quiet -p mork-assets -- unpack "$(content_dir base)" "$assets_dir"
prepare "actor fixtures" scripts/fixtures.sh
prepare "build rust tests" cargo nextest run --workspace --cargo-quiet --no-run
prepare "build linux" scripts/build.sh linux
prepare "build asan" scripts/build.sh asan
[ "${MORK_WINE:-0}" != 1 ] || prepare "build windows" scripts/build.sh windows
prepare "build ui analyzer" scripts/ui-analyze.sh build

whole_budget=${TEST_BUDGET_SECONDS:?TEST_BUDGET_SECONDS is set in mise.toml}
mkdir -p "$run_dir"
# Off CI the whole run carries a stamp, which judges whether its time counts.
suite_stamp=$run_dir/suite.stamp
# The client log that names the GPU the suite's windows were drawn on, which an earlier run's must
# not do for this one.
suite_gpu_log=$run_dir/window-smoke-client.log

# suite_judge <status>: off CI, on any exit but one by a signal, which runs no EXIT trap, ends the
# suite's stamp (budget_stamp_end) and judges the run (budget_judge), <status> being the one it
# would exit with. Its windows were drawn by the software rasteriser under a virtual X server. A
# failure that was not measured is its tests' alone, so its stamp is not ended for a judgement. Any
# failure to end the stamp but the machine's fails the suite.
suite_judge() {
    trap - EXIT
    suite_status=$1
    [ "$suite_status" -eq 0 ] || [ "$suite_measured" = yes ] || exit "$suite_status"
    if ! budget_stamp_end "$suite_stamp" $$ "$suite_status" "$suite_gpu_log" "$xvfb_render_path"; then
        [ "$suite_status" -ne 0 ] || suite_status=1
        exit "$suite_status"
    fi
    budget_judge "the suite" "$whole_budget" "$suite_stamp" "$others_percent" "$measure_lock" "$suite_status"
}

if [ "${MORK_CI:-0}" != 1 ]; then
    others_percent=${TEST_OTHERS_PERCENT:?TEST_OTHERS_PERCENT is set in mise.toml}
    quiet_wait=${TEST_QUIET_WAIT_SECONDS:?TEST_QUIET_WAIT_SECONDS is set in mise.toml}
    measure_lock=${MORK_MEASURE_LOCK:-}
    suite_measured=no
    # A measured run starts only on a quiet host (budget_wait_quiet), after the builds, which are
    # not part of what it measures.
    if budget_measured "$measure_lock"; then
        suite_measured=yes
        budget_wait_quiet "the suite" "$others_percent" "$quiet_wait" "$measure_lock"
    fi
    rm -f "$suite_gpu_log"
    scripts/stamp.sh begin "$suite_stamp" suite $$
    trap 'suite_judge $?' EXIT
fi
step "stamp enforcement" scripts/stamp-test.sh
# The measurements of the Rust tests carry a stamp too, in the folder of the suite's runs.
scripts/stamp.sh begin "$run_dir/rust-tests.stamp" test $$
step "rust tests" cargo nextest run --workspace --cargo-quiet
scripts/stamp.sh end "$run_dir/rust-tests.stamp" $$ headless
step "client linux" scripts/client-test.sh linux
step "unit linux" scripts/unit-test.sh linux
step "ui analyze" scripts/ui-analyze.sh
step "ui linux" scripts/ui-test.sh linux
drawn_step "window without assets" scripts/window-smoke.sh
drawn_step "window ui" scripts/window-ui.sh
drawn_step "window play" scripts/window-play.sh
step "client asan" scripts/client-test.sh asan
step "unit asan" scripts/unit-test.sh asan
step "ui asan" scripts/ui-test.sh asan
[ "${MORK_WINE:-0}" != 1 ] || step "client windows" scripts/client-test.sh windows
[ "${MORK_WINE:-0}" != 1 ] || step "ui windows" scripts/ui-test.sh windows
[ "${MORK_WINE:-0}" != 1 ] || step "unit windows" scripts/unit-test.sh windows

if [ "${MORK_CI:-0}" = 1 ]; then
    echo "the suite took $budget_spent s of the $whole_budget s it is held to on the build host"
    budget_hold "the suite but its drawn steps" "$budget_spent_undrawn" \
        "${CI_TEST_BUDGET_SECONDS:?CI_TEST_BUDGET_SECONDS is set in mise.toml}"
fi
# Off CI, the run is judged when it exits (suite_judge).
