#!/usr/bin/env bash
# The suite: the steps below, each named where it runs. MORK_WINE=1 adds the Windows build under
# wine, which needs wine installed. Everything is built first, outside the time budget. Which steps
# the budget holds depends on where the suite runs:
# - Off CI, the run carries a stamp, and only a measured run's time counts (D-4DCUEZRCVRYPM5K4). It
#   is taken on the performance governor and judged against TEST_PERFORMANCE_BUDGET_SECONDS; with
#   that empty, no limit is set, and the run reports its time and neither passes nor fails for it.
#   The suite's time is taken on the measuring host, a quiet machine apart from the build host,
#   whose load would void the run (D-P3OJF4OCK3VFPXCE): at each overarching review and each
#   milestone measure, the lead runs `mise run test --measured` there, bare, through
#   `mise run suite-measure` on the build host (suite-measure.sh).
#   MORK_MEASURE_LOCK names the file every measured run on the host holds exclusively, and every
#   build shared; it comes from the host's own mise config, which `mise run` provides, so no repo
#   file names it. A measured run takes that lock itself, as deploy's measurements take the target's, so
#   it is refused under a caller's flock(1) of it, where its own request would wait on the
#   caller's for ever; a run
#   without --measured under a caller's exclusive hold, which would be measured without the wait
#   for a quiet host, is refused too.
#   - A run without --measured is not measured: its tests decide its exit, and one that passed says
#     on one line that its time is not judged and how to have it counted.
#   - A measured run holds the lock shared through its builds, as every build does. On a governor
#     other than performance it is then void at once. Any other waits, without the lock, until other
#     processes use at most TEST_OTHERS_PERCENT of the machine's CPU, then takes the lock
#     exclusively and judges the load again under it; on load that came back by then it lets go
#     of the lock and waits again. So builds and deploys, which take the lock shared, go on while it
#     waits, and it starts only on a quiet host, within TEST_QUIET_WAIT_SECONDS in all
#     (`harness wait-quiet`). It is judged on any exit but one by a signal, which is not judged: one
#     whose stamp holds, names performance and shows other processes at most at TEST_OTHERS_PERCENT
#     during it, and whose Rust tests' stamp, if the run got to end it, holds and names performance
#     too, fails as its tests did, saying its failure counts, or passes, failing on its time only
#     over a limit that is set. One that misses any, or whose host was not quiet within the wait, is
#     void, neither pass nor fail, a failed one too, whose failure is then not judged: it says so on
#     its own line and exits with status 3, the harness's for a void run, to be run again
#     (`harness judge`).
# - On CI (MORK_CI=1, which ci.yml sets), no time budget is held: a shared runner's speed swings the
#   steps by more than a budget could tell from growth, and one that trips on that blocks merges
#   without saying anything about the suite. The pinned suite tests are held each to their own
#   target (.config/test-targets.txt).
# The suite runs on the measured view, 128 m by 48 m, as the reference machine does, so that the tests
# pinned to its workload (`world::viewer` against .config/test-targets.txt) keep it whatever the shipped
# default is. It is selected here, and every reader of compiled content follows (env.sh's content_root,
# test-support's `compiled`, the harness's layout). The shipped tree is compiled and validated beside
# it below, so its default is covered too.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
select_content_tree "$reference_view"
cd "$here"

die() { echo "test: $*" >&2; exit 2; }

measured=no
case "${1-}:$#" in
    :0) ;;
    --measured:1) measured=yes ;;
    *) die "usage: test.sh [--measured]" ;;
esac
measure_lock=${MORK_MEASURE_LOCK:-}
if [ "${MORK_CI:-0}" = 1 ]; then
    [ "$measured" = no ] || die "a run on CI is not measured; --measured is for the measuring host"
elif [ "$measured" = yes ]; then
    [ -n "$measure_lock" ] || die "a measured run takes the lock MORK_MEASURE_LOCK names in the host's mise config, which names none"
    # Assigned first, so that a harness that did not build fails the script rather than answer.
    held=$(harness lock-held "$measure_lock")
    [ "$held" = none ] || die "a measured run takes $measure_lock itself; run it bare, not under a flock of it"
    # Its builds hold the lock shared, as every build does, on a descriptor closed once they are done.
    budget_lock_shared test "$measure_lock"
elif [ -n "$measure_lock" ]; then
    measured_status=0
    harness measured "$measure_lock" || measured_status=$?
    case $measured_status in
        0) die "under $measure_lock held exclusively the run would be measured without its wait for a quiet host; for a measured run: mise run test --measured, bare" ;;
        1) ;;
        *) die "the harness did not run (status $measured_status), so whether the run holds $measure_lock cannot be told" ;;
    esac
fi

# The shipped tree, compiled and validated, which no step of the suite reads.
prepare "shipped content" env -u MORK_MEASURED_VIEW scripts/content.sh
# The actor fixtures compile the measured tree first (content.sh), the suite's one compile of what its
# steps read.
prepare "content and actor fixtures" scripts/fixtures.sh
# The tests read the unpacked release (the dolls', the C API's), which fixtures.sh unpacks only when
# it makes a set.
prepare "unpack assets" assets_unpack
# The harness, which the steps call through env.sh's `harness`, built here under the builds' hold. The
# lock queries above may have built it before that hold, as env.sh's `harness` says.
# Every later call runs a copy of it, without asking cargo again (env.sh's `harness`): cargo puts
# another build of it at its own path with the workspace's tests, and puts this one back when a step
# runs it through cargo (measure-test.sh), while the steps beside that one run it. The copy is in a
# folder of this run's own, as two suites of one checkout may run at once, and every end of the run
# below removes it, after the last call of the harness.
prepare "build harness" cargo build --quiet -p mork-harness
mkdir -p "$run_dir"
suite_harness=$(mktemp -d "$run_dir/suite-harness.XXXXXX")
harness_remove() { rm -rf -- "$suite_harness"; }
trap harness_remove EXIT
cp "$cargo_dir/debug/mork-harness" "$suite_harness/mork-harness"
export MORK_HARNESS=$suite_harness/mork-harness
prepare "build rust tests" cargo nextest run --workspace --cargo-quiet --no-run
prepare "build linux" scripts/build.sh linux
prepare "build asan" scripts/build.sh asan
[ "${MORK_WINE:-0}" != 1 ] || prepare "build windows" scripts/build.sh windows
prepare "build ui analyzer" scripts/ui-analyze.sh build

whole_budget=${TEST_PERFORMANCE_BUDGET_SECONDS?TEST_PERFORMANCE_BUDGET_SECONDS is in mise.toml, empty for no limit}
mkdir -p "$run_dir"
# Off CI the whole run carries a stamp, which judges whether its time counts.
suite_stamp=$run_dir/suite.stamp
# The client log that names the GPU the suite's windows were drawn on, which an earlier run's must
# not do for this one.
suite_gpu_log=$run_dir/window-smoke-client.log
# The Rust tests' stamp, named once this run has ended it: the judgement of a measured run reads it
# too. A run that stops before then is judged without it, and an earlier run's is never read.
tests_stamp=

# suite_judge <status>: off CI, on any exit but one by a signal, ends the suite's stamp (`harness
# stamp-end`) and judges the run (`harness judge`), <status> being the one it would exit with; it
# exits with the verdict. Its windows were drawn by the software rasteriser under a virtual X server.
# A failure that was not measured is its tests' alone, so its stamp is not ended for a judgement. Any
# failure to end the stamp but the machine's fails the suite.
suite_judge() {
    local verdict=0
    trap - EXIT
    # Steps are left only where running them went wrong, and what is judged is a host without them.
    steps_end
    suite_verdict "$1" || verdict=$?
    # Here, as bash runs no EXIT trap that is set while one runs.
    harness_remove
    exit "$verdict"
}
# suite_verdict <status>: what suite_judge exits with.
suite_verdict() {
    local suite_status=$1 suite_render_path
    [ "$suite_status" -eq 0 ] || [ "$measured" = yes ] || return "$suite_status"
    suite_render_path=$(harness xvfb-render-path) || return $?
    harness stamp-end "$suite_stamp" $$ "$suite_status" "$suite_gpu_log" "$suite_render_path" || return $?
    harness judge "the suite" "$whole_budget" "$budget_spent" "$suite_stamp" "$others_percent" "$measure_lock" \
        "$suite_status" "$tests_stamp"
}

# The steps that run at once are process groups of their own (budget.sh), so a signal ends them here,
# and so does an error; off CI the judgement, below, ends them then.
trap 'steps_end; harness_remove' EXIT
trap 'steps_end; exit 129' HUP
trap 'steps_end; exit 130' INT
trap 'steps_end; exit 143' TERM
if [ "${MORK_CI:-0}" != 1 ]; then
    others_percent=${TEST_OTHERS_PERCENT:?TEST_OTHERS_PERCENT is set in mise.toml}
    quiet_wait=${TEST_QUIET_WAIT_SECONDS:?TEST_QUIET_WAIT_SECONDS is set in mise.toml}
    # A measured run starts only on a quiet host, under the lock it takes once the host is quiet
    # (budget_wait_quiet), after the builds, which are not part of what it measures; it lets go of
    # their shared hold first.
    if [ "$measured" = yes ]; then
        exec 9>&-
        budget_wait_quiet "the suite" "$others_percent" "$quiet_wait" "$measure_lock"
    fi
    rm -f "$suite_gpu_log"
    harness stamp begin "$suite_stamp" suite $$
    trap 'suite_judge $?' EXIT
    # A run that a signal ends is not judged (D-4DCUEZRCVRYPM5K4). bash runs the EXIT trap for a
    # signal too, so each signal lets go of the judgement first.
    trap 'trap - EXIT; steps_end; harness_remove; exit 129' HUP
    trap 'trap - EXIT; steps_end; harness_remove; exit 130' INT
    trap 'trap - EXIT; steps_end; harness_remove; exit 143' TERM
fi
# The scripts' own tests run at once: each is one shell that mostly waits on the processes it starts,
# and writes only in folders of its own under run_dir, beside cargo's tree, which cargo locks itself.
steps_at_once \
    "measurement glue" scripts/measure-test.sh -- \
    "prune builds" scripts/prune-builds-test.sh -- \
    "wall check" scripts/wall-check-test.sh -- \
    "private content" scripts/private-content-test.sh -- \
    "push guard" scripts/pre-push-test.sh -- \
    "integrate" scripts/integrate-test.sh -- \
    "client objects" scripts/objects-test.sh
# The ledger of the tests that start a server names only tests there are (D-XZPKTZAKR3B25SHE).
server_ledger() {
    cargo nextest list --workspace --cargo-quiet -E 'package(mork-server) & (kind(test) | kind(lib))' --run-ignored all \
        --message-format json | harness ledger server/tests/servers.txt
}
step "server ledger" server_ledger
# nextest keeps its store, where the suite's profile writes each test's time, in the checkout unless a
# tool config names another place; the suite's goes into its run folder, as its other reports do.
nextest_store=$run_dir/nextest
case $nextest_store in *"'"*) die "nextest's store cannot be $nextest_store: its config quotes it in ''" ;; esac
nextest_config=$run_dir/nextest-store.toml
printf "[store]\ndir = '%s'\n" "$nextest_store" > "$nextest_config"
junit=$nextest_store/suite/junit.xml
rm -f "$junit"
# The measurements of the Rust tests carry a stamp too, in the folder of the suite's runs.
harness stamp begin "$run_dir/rust-tests.stamp" test $$
# The tests' times are shown after them, of a failed run too, when the slowest matter most;
# scripts/suite-times.sh shows them against main's CI runs, as CI's job summary does at every merge.
rust_tests() {
    local status=0
    cargo nextest run --workspace --cargo-quiet --profile suite --tool-config-file "mork:$nextest_config" || status=$?
    [ ! -s "$junit" ] || harness suite-times .config/test-targets.txt "$junit"
    return "$status"
}
step "rust tests" rust_tests
# Ended as the suite's is: a governor or power line that changed is recorded, which fails nothing
# here and voids a measured run when it is judged (suite_judge).
harness stamp-end "$run_dir/rust-tests.stamp" $$ 0 || exit $?
tests_stamp=$run_dir/rust-tests.stamp
# What opens no window runs at once: each variant's client test has a folder of its own, its servers take
# ports of their own, and the others write a log each. nextest runs no doc tests; these are the code that must not
# compile (`content::Content`'s).
steps_at_once \
    "rust doc tests" cargo test --doc --workspace --quiet -- \
    "client linux" scripts/client-test.sh linux -- \
    "unit linux" scripts/unit-test.sh linux -- \
    "ui analyze" scripts/ui-analyze.sh -- \
    "ui linux" scripts/ui-test.sh linux -- \
    "client asan" scripts/client-test.sh asan -- \
    "unit asan" scripts/unit-test.sh asan -- \
    "ui asan" scripts/ui-test.sh asan
# The windows are drawn in software, which takes every core, and wait on real time: one after another.
step "window without assets" harness run window-smoke
step "window ui" harness run window-ui
step "window play" harness run window-play
[ "${MORK_WINE:-0}" != 1 ] || step "client windows" scripts/client-test.sh windows
[ "${MORK_WINE:-0}" != 1 ] || step "unit windows" scripts/unit-test.sh windows
[ "${MORK_WINE:-0}" != 1 ] || step "ui windows" scripts/ui-test.sh windows

if [ "${MORK_CI:-0}" = 1 ]; then
    if [ -n "$whole_budget" ]; then
        echo "the suite took $budget_spent s of the $whole_budget s it is held to on the measuring host"
    else
        echo "the suite took $budget_spent s; no limit is set for a run on performance on the measuring host"
    fi
    # The pinned suite tests, each against its target, which is in seconds of CI's runner.
    harness suite-targets .config/test-targets.txt "$junit"
fi
# Off CI, the run is judged when it exits (suite_judge).
