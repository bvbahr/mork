# shellcheck shell=bash
# Sourced by check.sh, analysis.sh and test.sh, which run named steps, after env.sh: prints what each took, and
# fails the whole run when its counted steps overran the time budget (`harness budget`), so a slow
# suite is a failure to fix rather than a habit. The measurement law, which judges whether a run's
# time or its failure means anything, is the harness's (tools/harness: the stamp, the measurement
# lock, the wait for a quiet host, the verdicts and the run table in runs.rs); what stays here is
# the shell's side of it: the lock taken on a descriptor of the script's own, which a process the
# script starts cannot open for it, and the thin wrappers that ask the harness: the gate below.
# world.sh, scenarios.sh and bundle-run.sh source it for those, deploy.sh for
# its lock; the bundle ships it for them.

# Every counted step.
budget_spent=0

# run_step <kind: prepare|step> <name> <command...>
run_step() {
    kind=$1 name=$2
    shift 2
    case $kind in
        prepare | step) ;;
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
}

# step <name> <command...>: counts against the budget wherever it runs.
step() { run_step step "$@"; }

# prepare <name> <command...>: builds what the steps need. A cold cache makes it slow for reasons
# that have nothing to do with how fast the suite is, so the budget does not count it.
prepare() { run_step prepare "$@"; }

# steps_at_once <name> <program> [<argument>...] [-- <name> <program> [<argument>...]]...: counted
# steps that run beside one another, each a program of its own and no shell function, which writes
# nothing another of them reads or writes, but what the tool that writes it locks itself. Each one's
# output, stdout and stderr, is kept and shown whole, in the order given, as soon as it and those
# before it have ended. A step that fails is named with its status, and once all have ended and been
# shown, the script ends with the first such status. What the budget counts is the time that passed,
# from the first start to the last end, not the sum of the steps' own times.
# Each step is a process group of its own, which Ctrl-C and any other signal to the script's group
# miss: a step's background jobs ignore SIGINT, and a step that died of one would leave them running
# where nothing can find them. So the caller traps HUP, INT, TERM and EXIT and ends the steps with
# steps_end before it ends, EXIT for an error in here while steps still run. What a step that has
# ended left running in its group is ended with it; what a step puts in a session of its own is the
# step's to end, and one that is killed outright leaves that running.
steps_pids=()
# The last background process noted in steps_pids, or the last before any step.
steps_last=""
steps_names=()
steps_shown=0
steps_out=""
steps_at_once() {
    local names=() words pids=() statuses=() lasted=() began now took ended status i failed=0 left
    mkdir -p "${run_dir:?}"
    steps_shown=0
    steps_last=${!:-}
    steps_out=$(mktemp -d "$run_dir/steps.XXXXXX")
    began=$(date +%s)
    while [ "$#" -gt 0 ]; do
        names+=("$1")
        steps_names+=("$1")
        shift
        words=()
        while [ "$#" -gt 0 ] && [ "$1" != -- ]; do
            words+=("$1")
            shift
        done
        [ "$#" = 0 ] || shift
        # A background command of a shell without job control starts with SIGINT and SIGQUIT ignored,
        # which its own traps cannot undo: env gives them back. setsid forks no further here, so $! is
        # the step and names its group.
        env --default-signal=INT,QUIT setsid "${words[@]}" > "$steps_out/${#pids[@]}" 2>&1 &
        steps_pids+=($!)
        steps_last=$!
        pids+=($!)
    done
    left=${#pids[@]}
    while [ "$left" -gt 0 ]; do
        local unended=()
        for i in "${!pids[@]}"; do
            [ -n "${statuses[i]:-}" ] || unended+=("${pids[i]}")
        done
        # `wait -n` can miss a step that ended before it was called: bash 5.2.21 (Ubuntu 24.04, CI's
        # runner) then knows no such job, while a wait for that step alone still tells its status, 127
        # if it were lost. So a step whose process is gone is waited for alone, and so is the first
        # where `wait -n` knows none of them.
        ended=""
        status=0
        for i in "${unended[@]}"; do
            kill -0 "$i" 2> /dev/null || { ended=$i; break; }
        done
        if [ -n "$ended" ]; then
            wait "$ended" || status=$?
        else
            wait -n -p ended "${unended[@]}" 2> /dev/null || status=$?
            if [ -z "${ended:-}" ]; then
                ended=${unended[0]}
                status=0
                wait "$ended" || status=$?
            fi
        fi
        kill -- "-$ended" 2> /dev/null || true
        now=$(date +%s)
        for i in "${!pids[@]}"; do
            [ "${pids[i]}" = "$ended" ] || continue
            statuses[i]=$status
            unset "steps_pids[i]"
            lasted[i]=$((now - began))
        done
        left=$((left - 1))
        while [ -n "${statuses[steps_shown]:-}" ]; do
            echo "--- ${names[steps_shown]}"
            cat "$steps_out/$steps_shown"
            if [ "${statuses[steps_shown]}" = 0 ]; then
                echo "--- ${names[steps_shown]}: ${lasted[steps_shown]} s"
            else
                echo "--- ${names[steps_shown]}: failed with status ${statuses[steps_shown]} after ${lasted[steps_shown]} s"
                [ "$failed" != 0 ] || failed=${statuses[steps_shown]}
            fi
            steps_shown=$((steps_shown + 1))
        done
    done
    took=$(($(date +%s) - began))
    echo "--- the $steps_shown steps above ran at once: $took s"
    rm -rf -- "$steps_out"
    steps_pids=()
    steps_names=()
    steps_out=""
    [ "$failed" = 0 ] || exit "$failed"
    budget_spent=$((budget_spent + took))
}

# steps_end: ends the steps of steps_at_once that still run, with what they started: their tree
# (env.sh's kill_tree), then what is left in their group. Waits for them and shows what each step not
# yet shown had said, under its name.
steps_end() {
    local pid i
    [ -n "$steps_out" ] || return 0
    # A signal between a step's start and its noting: the shell's last background process is that step.
    [ "${!:-}" = "$steps_last" ] || steps_pids+=("$!")
    for pid in "${steps_pids[@]}"; do
        kill_tree "$pid"
        kill -- "-$pid" 2> /dev/null || true
    done
    [ "${#steps_pids[@]}" = 0 ] || wait "${steps_pids[@]}" 2> /dev/null || true
    for i in "${!steps_names[@]}"; do
        [ "$i" -ge "$steps_shown" ] || continue
        # Said where it can be: an output that takes nothing more may be why the steps are ended, and
        # the caller's own ending comes after this.
        { echo "--- ${steps_names[i]}: stopped" && cat "$steps_out/$i"; } || true
    done
    rm -rf -- "$steps_out"
    steps_pids=()
    steps_names=()
    steps_out=""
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
# the suite's run, or its harness build's, back until the host is quiet (`harness wait-quiet`).
# Given the lock, the run is measured, void off the performance governor: the harness takes the lock
# exclusively on descriptor 9, opened here on it, which the script keeps and the processes it starts
# inherit. A run that is void ends the script, with the harness's status.
budget_wait_quiet() {
    [ -z "${4:-}" ] || exec 9>> "$4"
    harness wait-quiet "$@" || exit $?
}

# budget_run_measures <run>: whether the run of that name measures, the one answer from the
# harness's run table (`harness runs measures`, tools/harness/src/runs.rs) that decides whether it
# waits for a quiet host, is judged void, and has its stamp held by deploy.sh (the gate below): a
# measurement measures unless it draws and is drawn in software, as MORK_SOFTWARE_RENDER=1 without
# MORK_DISPLAY asks (env.sh's display_needed), which measures nothing of the GPU. A run that does
# not measure, evidence such as doll-grounded among them, is neither waited for nor judged: its
# failure is its own, and it is never void. Only 0 (measures) and 1 (measures nothing) are answers;
# a name not in the table (exit 2) or a missing/failing harness ends the caller with that status.
budget_run_measures() {
    local status=0
    harness runs measures "$1" || status=$?
    [ "$status" -le 1 ] || exit "$status"
    return "$status"
}

# budget_run_listed <harness runs list option> <run>: whether that list of the harness's run table
# names the run. Captures the list before grepping so a missing or failing harness ends the caller
# even inside `!`, `if` or `||`, where bash disables errexit; `command` keeps an agent shell's
# exported grep function out of it (L-XWVFCA7F3VPDMFXR).
budget_run_listed() {
    local listed
    listed=$(harness runs "$1") || exit $?
    [ -n "$2" ] && [ -n "$listed" ] && command grep -qxF -- "$2" <<< "$listed"
}

# budget_run_display <run>: refuses a run that draws (`harness runs --drawn`) and has no display to
# draw on, exit 2, by env.sh's display_needed, which its callers, bundle-run.sh, scenarios.sh and
# trial.sh, source first. Each asks it before the run waits or starts anything, as a refused run
# measures nothing and a quiet machine would not change that; scenarios.sh and trial.sh, whose parts
# and rungs would each refuse, before the first of them.
budget_run_display() {
    ! budget_run_listed --drawn "$1" || display_needed "$1"
}

# The gate, the one way a run in the harness's table waits and is judged (D-V5L3RY3OGNJDL3DT), which
# the harness's frame and visit runs (tools/harness/src/run/gate.rs) and world.sh go through, and
# scenarios.sh's parts: budget_run_wait
# before its stamp begins, budget_run_verdict once its stamp has ended (`harness stamp-end`) and its
# numbers are out, which also checks what a drawn run's client drew with (the harness's,
# tools/harness/src/verdict.rs). bundle-run.sh refuses a run that draws with no display before either
# (budget_run_display). The wait, the verdict and the answer bundle-run.sh writes into the run's logs
# (budget_run_tell, which deploy.sh holds by `harness logs-hold`) all read the same run table in
# tools/harness/src/runs.rs, so a run moved in or out of the measurements moves its wait, its lock and
# its verdict together. The one run that keeps no stamp, client-test, measures nothing and meets the
# gate in bundle-run.sh: its answer told, the lock taken without the wait. Each stamped run ends its server
# and its stamp whatever its client did, and is judged before its client's or its server's failure
# fails it, so that a measurement that did not hold reads as void: a server, player or client that did
# not start among them, and nothing else ends the run between its stamp's begin and its end.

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
# numbers are out, before anything else fails it: the harness's verdict (`harness run-verdict`),
# which first refuses (exit 2) a drawn run whose client drew on the real display MORK_DISPLAY names
# with a software renderer, measurement or evidence alike, then ends a run that measures and does not
# count void, and judges none that measures nothing.
budget_run_verdict() {
    harness run-verdict "$1" "$2" "$3" "${4:-}" || exit $?
}

# budget_run_tell <run> <logs folder>: writes whether the run measures into the run's logs (`harness
# run-tell`), as bundle-run.sh does before the run waits, so that deploy.sh, on another machine, whose
# environment is not the run's (MORK_DEPLOY_ENV), reads the target's answer rather than work out its
# own.
budget_run_tell() {
    harness run-tell "$1" "$2"
}
