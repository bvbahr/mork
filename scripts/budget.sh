# shellcheck shell=bash
# Sourced by check.sh and test.sh, which run named steps, after env.sh: prints what each took, and
# fails the whole run when its counted steps overran the time budget (`harness budget`), so a slow
# suite is a failure to fix rather than a habit. The measurement law, which judges whether a run's
# time or its failure means anything, is the harness's (tools/harness: the stamp, the measurement
# lock, the wait for a quiet host and the verdicts); what stays here is the shell's side of it: the
# lock taken on a descriptor of the script's own, which a process the script starts cannot open for
# it, and which runs measure, which bundle-run.sh names: the gate below. world.sh, scenarios.sh,
# play.sh, frames.sh and bundle-run.sh source it for those, deploy.sh for its lock; the bundle ships
# it for them.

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

# together <name> <lane>...: a counted step whose lanes run side by side, each lane a function of the
# caller's that runs steps one after another. The budget counts the time the lanes took together,
# first start to last end, as the one step <name>, not their steps' times added up, which overlap and
# which sharing the machine stretches: a step's own line in its lane says what it took beside the
# others. Each lane's output is held and printed in the order of the lanes once all have ended, so
# that reports never interleave; a failed lane does not stop the others, and fails the step. A lane
# is a subshell, so what its steps count is lost with it: the lanes' step runs the budget counts
# is this one. Why lanes: a runner has a few cores, and a step that is mostly one process (cargo's
# last crates, a typecheck) leaves the rest idle, which the lanes' CPU-bound steps fill.
together() {
    local name=$1
    shift
    step "$name" together_run "$@"
}

# together_run <lane>...: together's lanes, and the held output that is its report.
together_run() {
    local held lane i failed=0 lanes=("$@")
    held=$(mktemp -d)
    remove_on_exit "$held"
    lane_pids=()
    trap 'together_stop; exit 129' HUP
    trap 'together_stop; exit 130' INT
    trap 'together_stop; exit 143' TERM
    for lane in "${lanes[@]}"; do
        "$lane" > "$held/$lane.out" 2>&1 &
        lane_pids+=("$!")
    done
    for i in "${!lanes[@]}"; do
        wait "${lane_pids[i]}" || failed=1
    done
    trap - HUP INT TERM
    for lane in "${lanes[@]}"; do
        cat "$held/$lane.out"
    done
    return "$failed"
}

# together_stop: ends the lanes on an interrupt, and everything they started.
# shellcheck disable=SC2329 # called by the trap
together_stop() {
    local pid
    for pid in "${lane_pids[@]}"; do kill_tree "$pid"; done
}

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
# machine with a measured run (budget_run_wait); it says on stderr, under <who>, that it waits. Such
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

# budget_run_measures <run>: whether the run of that name measures, the one answer that decides
# whether it waits for a quiet host, is judged void, and has its stamp held by deploy.sh (the gate
# below): it is one of the measurements bundle-run.sh names and, when it draws (bundle-run.sh's
# drawn), is not drawn in software, as MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY asks (env.sh's
# display_needed), which measures nothing of the GPU. A run that does not measure, evidence such as
# doll-grounded among them, is neither waited for nor judged: its failure is its own, and it is never
# void. A name that is not one of bundle-run.sh's runs ends the caller (exit 2).
budget_run_measures() {
    budget_run_listed --list "$1" \
        || { echo "budget_run_measures: '$1' is not one of bundle-run.sh's runs" >&2; exit 2; }
    budget_run_listed --measurements "$1" || return 1
    [ -z "${MORK_DISPLAY:-}" ] && [ "${MORK_SOFTWARE_RENDER:-}" = 1 ] || return 0
    ! budget_run_listed --drawn "$1"
}

# budget_run_listed <bundle-run.sh's list option> <run>: whether bundle-run.sh's list of that option
# names the run. grep reads the whole list, not -q: one that stops at its match closes the pipe while
# bundle-run.sh may still be printing, which pipefail would take for the list's failure.
budget_run_listed() {
    "${here:?budget_run_listed needs env.sh}/scripts/bundle-run.sh" "$1" | grep -xF -- "$2" > /dev/null
}

# budget_run_display <run>: refuses a run that draws (bundle-run.sh's drawn) and has no display to
# draw on, exit 2, by env.sh's display_needed, which its callers, bundle-run.sh, scenarios.sh and
# trial.sh, source first. Each asks it before the run waits or starts anything, as a refused run
# measures nothing and a quiet machine would not change that; scenarios.sh and trial.sh, whose parts
# and rungs would each refuse, before the first of them.
budget_run_display() {
    ! budget_run_listed --drawn "$1" || display_needed "$1"
}

# The gate, the one way a run of bundle-run.sh's waits and is judged (D-V5L3RY3OGNJDL3DT), which the
# frame runs (frames.sh), ui-screen.sh, world.sh and play.sh's shot go through, and scenarios.sh's
# parts: budget_run_wait before its stamp begins, budget_run_verdict once its stamp has ended
# (`harness stamp-end`) and its numbers are out, which also checks what a drawn run's client drew
# with (the harness's, tools/harness/src/verdict.rs). bundle-run.sh refuses a run that draws with no
# display before either (budget_run_display). Each asks budget_run_measures by the run's name and
# hands the answer to the harness, so a run moved in or out of bundle-run.sh's lists moves its wait,
# its lock and its verdict together; and bundle-run.sh writes the same answer into the run's logs
# (budget_run_tell), by which deploy.sh holds them (`harness logs-hold`). The runs that keep no
# stamp, pitch.sh, walkers.sh, action.sh, first-person.sh and client-test.sh, measure nothing and meet
# the gate in bundle-run.sh: their answer told, the lock taken without the wait. The ones that draw
# are refused with no display there too, as by their own display_needed; with no stamp, no verdict
# checks what drew them. Each stamped script ends its server (env.sh's
# server_end) and its stamp whatever its client did, and is judged before its client's or its
# server's failure fails it, so that a measurement that did not hold reads as void: a server, player
# or client that did not start among them (server_start, player_join and window_client fail rather
# than end the script), and nothing else ends the script between its stamp's begin and its end.

# budget_answer <run>: the gate's answer for the run as the harness takes it, into budget_answer:
# measures or nothing. A name that is not one of bundle-run.sh's ends the caller (budget_run_measures).
budget_answer() {
    budget_answer=nothing
    ! budget_run_measures "$1" || budget_answer=measures
}

# budget_run_wait <run> [<lock file>]: before the run's stamp begins. A run that measures waits for a
# quiet host (`harness run-wait`, by the limits mise.toml sets, which a bundle carries in its
# measure.env): given the lock, it takes it, measured, on descriptor 9, opened here on it, as
# bundle-run.sh does for a deploy's run; without it, a run that holds MORK_MEASURE_LOCK exclusively
# holds it as bundle-run.sh gave it, after its wait, and goes on at once, and any other waits without
# a lock, and is not measured. A run that measures nothing does not wait: given the lock, it takes it
# exclusively at once (budget_lock_exclusive), so that no measured run shares the machine with it, and
# it is never void.
budget_run_wait() {
    if ! budget_run_measures "$1"; then
        [ -z "${2:-}" ] || budget_lock_exclusive "$1" "$2"
        return 0
    fi
    [ -z "${2:-}" ] || exec 9>> "$2"
    harness run-wait "$@" || exit $?
}

# budget_run_verdict <run> <stamp> <why> [<render path>]: once the run's stamp has ended and its
# numbers are out, before anything else fails it: the harness's verdict (`harness run-verdict`) given
# the gate's answer, which first refuses (exit 2) a drawn run whose client drew on the real display
# MORK_DISPLAY names with a software renderer, measurement or evidence alike, then ends a run that
# measures and does not count void, and judges none that measures nothing.
budget_run_verdict() {
    budget_answer "$1"
    harness run-verdict "$1" "$2" "$3" "${4:-}" "$budget_answer" || exit $?
}

# budget_run_tell <run> <logs folder>: writes the gate's answer into the run's logs (`harness
# run-tell`), as bundle-run.sh does before the run waits, so that deploy.sh, on another machine, whose
# environment is not the run's (MORK_DEPLOY_ENV), reads the target's answer rather than work out its
# own.
budget_run_tell() {
    budget_answer "$1"
    harness run-tell "$1" "$2" "$budget_answer"
}
