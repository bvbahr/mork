#!/usr/bin/env bash
# The suite's measured run on the measuring host, from the build host (D-P3OJF4OCK3VFPXCE):
# `suite-measure.sh [--harness-build] [commit]`, main by default.
# Default mode pushes the commit to the measuring host's checkout and runs `mise run test --measured`
# there, bare, streaming its lines back, and says last how it ended.
# `--harness-build` (D-SW75FPCZYXXXX77O, harness-process PLAN.md Q5) reuses the same push, lock,
# quiet wait and remote runner to measure `mork-harness`'s cold dev, warm dev and cold release build
# times on the measuring host for `commit` (in a temporary git worktree and temporary target folder
# outside the checkout, so an older commit that predates this mode can be measured and the checkout
# stays clean).
# Its exit status is the run's (test.sh / wait-quiet: 3 for a void run); 255 is ssh's, when it lost
# the host after the push, which hangs up a run there, unjudged; a run that did not start, here or
# there (a host it cannot reach fails the push), says `suite-measure: not started: <why>` and exits 2.
# The host comes from this host's own config, so no repo file names it:
#   MORK_SUITE_HOST  the ssh destination (required)
#   MORK_SUITE_DIR   the checkout there, relative to its home unless absolute (default devel/mork);
#                    mise is on its login shell's PATH
# The commit is pushed as the checkout's branch `measured` (plus `measured-target` when
# `--harness-build` measures a commit other than HEAD) and checked out there detached, under a lock
# of the checkout's own held across the run, so that a second run waits rather than change the tree
# under the first; the push itself comes before that lock, so a second caller's push runs under the
# first's run, as other processes' load, which can void it but not falsify it. A checkout with
# changes of its own, untracked files among them, measures nothing, as the run would not be the
# commit's. The checkout stays as the run left it: detached at the checked-out commit, its `main`
# where it was.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

die() { echo "suite-measure: not started: $*" >&2; exit 2; }

# shellcheck disable=SC2329 # invoked via EXIT trap
cleanup_harness_build() {
    if [ -n "${harness_build_wt:-}" ] && [ -d "$harness_build_wt" ]; then
        git -C "$here" worktree remove --force "$harness_build_wt" 2> /dev/null || true
    fi
    [ -z "${harness_build_tmp:-}" ] || rm -rf -- "$harness_build_tmp"
    git -C "$here" worktree prune 2> /dev/null || true
}

# shellcheck disable=SC2329 # invoked via EXIT trap
harness_build_judge() {
    local build_status=$1 verdict_status=0
    trap - EXIT
    "$MORK_HARNESS" stamp-end "$harness_build_stamp" $$ "$build_status" || verdict_status=$?
    if [ "$verdict_status" -eq 0 ]; then
        cat "$harness_build_stamp" || verdict_status=$?
    fi
    if [ "$verdict_status" -eq 0 ]; then
        "$MORK_HARNESS" judge "harness build" "$harness_build_stamp" "$harness_build_others" "$harness_build_lock" \
            "$build_status" || verdict_status=$?
    fi
    cleanup_harness_build
    exit "$verdict_status"
}

run_harness_build() {
    local target_commit=$1 quiet_wait
    . "$(dirname "$0")/budget.sh"
    harness_build_lock=${MORK_MEASURE_LOCK:?MORK_MEASURE_LOCK is set in the measuring host mise config}
    harness_build_others=${TEST_OTHERS_PERCENT:?TEST_OTHERS_PERCENT is set in mise.toml}
    quiet_wait=${TEST_QUIET_WAIT_SECONDS:?TEST_QUIET_WAIT_SECONDS is set in mise.toml}

    harness_build_tmp=$(mktemp -d "${TMPDIR:-/tmp}/mork-harness-build.XXXXXX")
    harness_build_wt=$harness_build_tmp/worktree
    harness_build_stamp=$harness_build_tmp/harness-build.stamp
    trap cleanup_harness_build EXIT
    trap 'exit 129' HUP
    trap 'exit 130' INT
    trap 'exit 143' TERM

    git -C "$here" worktree add --quiet --detach "$harness_build_wt" "$target_commit"

    # Build the bootstrap harness under the shared measurement lock into a temporary target dir so
    # wait-quiet runs fast without touching the checkout's own cargo target dir or racing a measured run.
    budget_lock_shared "suite-measure" "$harness_build_lock"
    CARGO_TARGET_DIR=$harness_build_tmp/wait cargo build --quiet --manifest-path "$here/Cargo.toml" -p mork-harness
    exec 9>&-
    export MORK_HARNESS=$harness_build_tmp/wait/debug/mork-harness

    budget_wait_quiet "harness build" "$harness_build_others" "$quiet_wait" "$harness_build_lock"

    # Record the machine, its load and the target worktree's code identity around the timed builds
    # (D-RD4M4XKIL3AKTVZI), and judge void conditions on exit unless ended by a signal (D-4DCUEZRCVRYPM5K4).
    MORK_ROOT=$harness_build_wt "$MORK_HARNESS" stamp begin "$harness_build_stamp" suite $$
    trap 'harness_build_judge $?' EXIT
    trap 'trap cleanup_harness_build EXIT; exit 129' HUP
    trap 'trap cleanup_harness_build EXIT; exit 130' INT
    trap 'trap cleanup_harness_build EXIT; exit 143' TERM

    time_build() {
        local label=$1 target=$2
        shift 2
        local start end ms
        start=$(date +%s%3N)
        (cd "$harness_build_wt" && CARGO_TARGET_DIR=$target cargo build --quiet -p mork-harness "$@")
        end=$(date +%s%3N)
        ms=$((end - start))
        printf "%s: %d.%03d s\n" "$label" "$((ms / 1000))" "$((ms % 1000))"
    }

    time_build "dev cold (ceiling 10 s)" "$harness_build_tmp/dev"
    touch "$harness_build_wt/tools/harness/src/main.rs"
    time_build "dev warm (ceiling 2 s)" "$harness_build_tmp/dev"
    time_build "release cold (ceiling 15 s)" "$harness_build_tmp/release" --release
}

# Internal measuring-host entry called by the remote bootstrap below.
if [ "${1:-}" = --run-harness-build ]; then
    [ "$#" -eq 2 ] || die "usage: suite-measure.sh --run-harness-build <commit>"
    run_harness_build "$2"
    exit 0
fi

mode=suite
if [ "${1:-}" = --harness-build ]; then
    mode=harness-build
    shift
fi

[ "$#" -le 1 ] || die "usage: suite-measure.sh [--harness-build] [commit]"
wanted=${1:-main}
commit=$(git -C "$here" rev-parse --verify --quiet "$wanted^{commit}") || die "$wanted names no commit"
host=${MORK_SUITE_HOST:-}
[ -n "$host" ] || die "MORK_SUITE_HOST names the ssh destination of the measuring host, in this host's own config"
dir=${MORK_SUITE_DIR:-devel/mork}

if [ "$mode" = harness-build ]; then
    checkout_commit=$(git -C "$here" rev-parse --verify --quiet "HEAD^{commit}") || die "HEAD names no commit"
    refspecs=("$checkout_commit:refs/heads/measured")
    [ "$commit" = "$checkout_commit" ] || refspecs+=("$commit:refs/heads/measured-target")
else
    checkout_commit=$commit
    refspecs=("$commit:refs/heads/measured")
fi

GIT_SSH_COMMAND='ssh -o BatchMode=yes' git -C "$here" push --quiet --force "$host:$dir" "${refspecs[@]}" \
    || die "could not push $commit to $host:$dir"

# Run by the login shell there, given the checkout, the commit to check out, the lock wait in
# seconds (two hours, the quiet wait's hour and another run's suite many times over), the mode, and
# the commit to measure. A process a run left behind holds the lock, which every process of the run
# inherits, and would hold the next run for ever.
# shellcheck disable=SC2016 # expanded there
there='not_started() { echo "suite-measure: not started: $*" >&2; exit 2; }
cd "$1" || not_started "no checkout $1"
lock=$(git rev-parse --git-path suite-measure.lock) || not_started "$PWD is no checkout"
{ exec 8>> "$lock"; } 2> /dev/null || not_started "cannot open $PWD/$lock"
if ! flock -n 8; then
    echo "suite-measure: waiting for the measured run in $PWD to end"
    flock -w "$3" 8 || not_started "$PWD/$lock still held after $3 s; a process of an earlier run may hold it"
fi
changes=$(git status --porcelain) || not_started "git cannot tell whether $PWD has changes"
[ -z "$changes" ] || not_started "$PWD has changes of its own, so nothing is measured"
git -c advice.detachedHead=false checkout --quiet --detach "$2" || not_started "cannot check out $2"
if [ "$4" = harness-build ]; then
    exec mise x -- scripts/suite-measure.sh --run-harness-build "$5"
fi
exec mise run test --measured'

echo "suite-measure: $commit on $host"
status=0
remote_run "$host" "$(quote bash -lc "$there" suite-measure "$dir" "$checkout_commit" 7200 "$mode" "$commit")" | strip_cr || status=$?
echo "suite-measure: the run of $commit on $host exited $status"
exit "$status"
