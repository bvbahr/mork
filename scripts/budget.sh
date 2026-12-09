# shellcheck shell=bash
# Sourced by check.sh and test.sh, which run named steps, after env.sh: prints what each took, and
# fails the whole run when its counted steps overran the time budget (`harness budget`), so a slow
# suite is a failure to fix rather than a habit. The measurement law, which judges whether a run's
# time or its failure means anything, is the harness's (tools/harness: the stamp, the measurement
# lock, the wait for a quiet host and the verdicts); what stays here is the shell's side of it: the
# lock taken on a descriptor of the script's own, which a process the script starts cannot open for
# it, and which runs measure, which bundle-run.sh names. world.sh, frames.sh, deploy.sh and
# bundle-run.sh source it for those; the bundle ships it for them.

# Every counted step, and of those every one but the software-drawn ones, which a runner's speed
# swings most.
budget_spent=0
budget_spent_undrawn=0

# run_step <kind: prepare|step|drawn_step> <name> <command...>
run_step() {
    kind=$1 name=$2
    shift 2
    case $kind in
        prepare | step | drawn_step) ;;
        *)
            echo "run_step: unknown kind of step: $kind" >&2
            exit 2
            ;;
    esac
    began=$(date +%s)
    echo "--- $name"
    "$@"
    took=$(($(date +%s) - began))
    echo "--- $name: $took s"
    [ "$kind" = prepare ] || budget_spent=$((budget_spent + took))
    [ "$kind" != step ] || budget_spent_undrawn=$((budget_spent_undrawn + took))
}

# step <name> <command...>: counts against the budget wherever it runs.
step() { run_step step "$@"; }

# drawn_step <name> <command...>: a step whose windows a software rasteriser draws under a virtual
# X server. A runner's speed swings its time most, so it counts against a budget held on a known
# machine (budget_spent) and not against one held on a shared runner (budget_spent_undrawn).
drawn_step() { run_step drawn_step "$@"; }

# prepare <name> <command...>: builds what the steps need. A cold cache makes it slow for reasons
# that have nothing to do with how fast the suite is, so the budget does not count it.
prepare() { run_step prepare "$@"; }

# budget_hold <what> <seconds spent> <limit in seconds>: says what the run took of its budget, and
# ends the script when it took more.
budget_hold() { harness budget "$@" || exit $?; }

# budget_finish <what> <limit in seconds>: holds every counted step to the limit.
budget_finish() { budget_hold "$1" "$budget_spent" "$2"; }

# budget_lock_shared <who> <lock file>: takes the measurement lock shared, as every build does, on
# descriptor 9, the one a measured run takes it exclusively on (budget_wait_quiet); a measured run
# holding it, the take says on stderr, under <who>, that it waits. The caller closes the descriptor
# once its builds are done.
budget_lock_shared() {
    exec 9>> "$2"
    flock -s -n 9 || { echo "$1: waiting for a measured run here to let go of $2" >&2; flock -s 9; }
}

# budget_lock_exclusive <who> <lock file>: takes the lock exclusively on descriptor 9 with no wait
# for a quiet host and no judgement, for a run that measures nothing and must still not share the
# machine with a measured run (bundle-run.sh); it says on stderr, under <who>, that it waits. Such
# a run is never void, so its wait is not bounded as a measured run's is (L-FXIA5XY2XRURSIEF).
budget_lock_exclusive() {
    exec 9>> "$2"
    flock -x -n 9 || { echo "$1: waiting for the runs that hold $2 to let go of it" >&2; flock -x 9; }
}

# budget_wait_quiet <what> <others' limit in percent> <longest wait in seconds> [<lock file>]: holds
# a run back until the host is quiet (`harness wait-quiet`). Given the lock, the run is measured: the
# harness takes the lock exclusively on descriptor 9, opened here on it, which the script keeps and
# the processes it starts inherit. A run that is void ends the script, with the harness's status.
budget_wait_quiet() {
    [ -z "${4:-}" ] || exec 9>> "$4"
    harness wait-quiet "$@" || exit $?
}

# budget_run_wait <what> [<lock file>]: the same wait before a run that measures apart from the suite
# (`harness run-wait`), by the limits mise.toml sets, which a bundle carries in its measure.env.
budget_run_wait() {
    [ -z "${2:-}" ] || exec 9>> "$2"
    harness run-wait "$@" || exit $?
}

# budget_run_measures <run>: whether the run of that name measures, the one answer that decides
# whether it waits for a quiet host and is judged void: it is one of the measurements bundle-run.sh
# names and, when it draws (bundle-run.sh's drawn), is not drawn in software, as
# MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY asks (env.sh's display_needed), which measures nothing
# of the GPU. A run that does not measure, evidence such as doll-close among them, is neither waited
# for nor judged: its failure is its own, and it is never void. A name that is not one of
# bundle-run.sh's runs ends the caller (exit 2).
budget_run_measures() {
    "${here:?budget_run_measures needs env.sh}/scripts/bundle-run.sh" --list | grep -qxF -- "$1" \
        || { echo "budget_run_measures: '$1' is not one of bundle-run.sh's runs" >&2; exit 2; }
    "$here/scripts/bundle-run.sh" --measurements | grep -qxF -- "$1" || return 1
    [ -z "${MORK_DISPLAY:-}" ] && [ "${MORK_SOFTWARE_RENDER:-}" = 1 ] || return 0
    ! "$here/scripts/bundle-run.sh" --drawn | grep -qxF -- "$1"
}
