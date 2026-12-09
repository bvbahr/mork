# shellcheck shell=sh
# Sourced by check.sh and test.sh, which run named steps: prints what each took, and fails the whole
# run when its counted steps overran the time budget, so a slow suite is a failure to fix rather
# than a habit. The suite's time is judged only on a measured run, which waits for a quiet host
# before it takes the measurement lock and starts (budget_wait_quiet); one whose conditions make its
# time or its failure mean nothing is void instead (budget_judge). The runs that measure apart from
# the suite (budget_run_measures) wait and are judged void by the same rules, through one gate
# (budget_run_wait, budget_run_verdict): world.sh, bench.sh and play.sh source it, the frame runs
# through frames.sh, and bundle-run.sh waits for every measurement under deploy; the bundle ships it
# for them. deploy.sh sources it for its lock and to hold a run's logs to its stamp
# (budget_logs_hold), and stamp-test.sh, through frames.sh, to prove each judgement.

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

# The exit status of a void run: it neither passed nor failed, and is run again.
budget_void=3

# budget_took <what> <seconds spent> <limit in seconds>: says what the run took of its budget.
budget_took() { echo "$1 took $2 s of its $3 s budget"; }

# budget_over <what> <seconds spent> <limit in seconds>: fails when the run took more.
budget_over() {
    if [ "$2" -gt "$3" ]; then
        echo "$1 is over its budget; make it faster, or raise the budget in mise.toml on purpose" >&2
        exit 1
    fi
}

# budget_hold <what> <seconds spent> <limit in seconds>
budget_hold() {
    budget_took "$@"
    budget_over "$@"
}

# budget_finish <what> <limit in seconds>: holds every counted step to the limit.
budget_finish() { budget_hold "$1" "$budget_spent" "$2"; }

# budget_lock_held <lock file>: how the run holds the lock: exclusive, shared or none. The run holds
# it on a descriptor of this shell's or of one of its ancestors': the flock(1) whose command the run
# is, as a build under `flock -s` holds it, or the shell that took it on a descriptor of its own, as
# `exec 9>> <file>; flock -x 9` does, every measured run among them (budget_wait_quiet). Each
# descriptor's /proc fdinfo lists the locks held through it, and a waiting request holds nothing and
# is not listed. fdinfo names the file by the device of its file system and its inode: the device
# stat reports is that one on ext4, where the build host keeps the lock, but not on a btrfs
# subvolume, where every lock would read as none.
budget_lock_held() {
    budget_lock_file=$(stat -L -c '%Hd %Ld %i' "$1" 2> /dev/null | awk '{ printf "%02x:%02x:%s", $1, $2, $3 }')
    [ -n "$budget_lock_file" ] || { echo none; return; }
    budget_lock_pid=$$
    while [ "$budget_lock_pid" -gt 1 ]; do
        # A descriptor closed while it is read, or an ancestor of another user's, says nothing.
        cat "/proc/$budget_lock_pid/fdinfo/"* 2> /dev/null || true
        # The fields after the command name, which may hold spaces, are the state and the parent.
        budget_lock_pid=$(awk '{ sub(/^.*\) /, ""); print $2 }' "/proc/$budget_lock_pid/stat")
    done | awk -v file="$budget_lock_file" '
        BEGIN { held = "none" }
        $1 == "lock:" && $3 == "FLOCK" && $7 == file { held = ($5 == "WRITE" || held == "exclusive") ? "exclusive" : "shared" }
        END { print held }'
}

# budget_lock_shared <who> <lock file>: takes the lock shared, as every build does, on descriptor 9,
# the one budget_wait_lock takes it exclusively on; a measured run holding it, the take says on
# stderr, under <who>, that it waits. The caller closes the descriptor once its builds are done.
budget_lock_shared() {
    exec 9>> "$2"
    flock -s -n 9 || { echo "$1: waiting for a measured run here to let go of $2" >&2; flock -s 9; }
}

# budget_lock_exclusive <who> <lock file>: takes the lock exclusively on descriptor 9 with no wait
# for a quiet host and no judgement, for a run that measures nothing and must still not share the
# machine with a measured run (budget_run_wait); it says on stderr, under <who>, that it waits. Such
# a run is never void, so its wait is not bounded as budget_wait_lock's is (L-FXIA5XY2XRURSIEF).
budget_lock_exclusive() {
    exec 9>> "$2"
    flock -x -n 9 || { echo "$1: waiting for the runs that hold $2 to let go of it" >&2; flock -x 9; }
}

# budget_measured <lock file>: whether the run is measured, which it is only while it holds the lock
# exclusively; with no lock named, no run is.
budget_measured() { [ -n "$1" ] && [ "$(budget_lock_held "$1")" = exclusive ]; }

# budget_quiet <share> <others' limit in percent>: the load rule (D-4DCUEZRCVRYPM5K4), and the one
# place it is applied: other processes' share of the machine's CPU, in percent and unrounded as
# stamp.sh's share and share-over give it, is at most the limit. A measured run waits for it before
# it starts (budget_wait_quiet), and is judged by it when it ends (budget_judge).
budget_quiet() { awk -v share="$1" -v limit="$2" 'BEGIN { exit !(share + 0 <= limit + 0) }'; }

# budget_share_said <share> <others' limit in percent> <over when>: the line that says the share.
budget_share_said() {
    awk -v share="$1" -v limit="$2" -v when="$3" 'BEGIN {
        printf "other processes used %.1f %% of the machine'"'"'s CPU %s; a run counts with at most %s %%\n", share, when, limit }'
}

# budget_void_exit <what> <why>: ends a run that is void, neither pass nor fail, whatever its time
# and its tests: it says why on a line of its own and exits with budget_void. That line goes to
# stdout beside the lines it judges, as a verdict on the run, not an error.
budget_void_exit() {
    echo "$1 is void, neither pass nor fail: $2; run it again"
    exit "$budget_void"
}

# budget_powersave <governor>: the governor rule (D-4DCUEZRCVRYPM5K4), and the one place it is
# applied: a stamp's governor, its line without the part's name, is plain powersave, the governor
# budgets are judged on (D-CBCY4M2MH23FPM7A). A measured run checks it before it waits
# (budget_wait_quiet), and is judged by it on its exit (budget_judge).
budget_powersave() { [ "$1" = powersave ]; }

# How long, in seconds, each sample of the machine's load lasts while a measured run waits for quiet.
budget_quiet_sample=10
# How often, in seconds, a measured run that waits says that it still does.
budget_wait_said=300

# budget_wait_quiet <what> <others' limit in percent> <longest wait in seconds> [<lock file>]: holds
# a run back until budget_quiet holds for other processes' share over the last budget_quiet_sample
# seconds, and says that share (D-4DCUEZRCVRYPM5K4). Given the lock, the run is measured and takes
# the lock itself, the one way a measured run waits: it waits without it, so that builds, which
# hold it shared, go on meanwhile, then takes it exclusively on descriptor 9, which it keeps and
# the processes it starts inherit, and judges the load again over a sample under it; load that
# came back by then lets go of the lock and waits again, within the same longest wait. A machine
# whose governor fails budget_powersave would leave a measured run void whatever its load, so it is
# void at once, without the wait. Without the lock, the run is not measured, holds no lock however
# its caller holds one, and is not judged by its governor. Load that comes back once the run has
# started is judged on its exit. A host not quiet, or a lock not free, within the longest wait
# leaves the run void, as one that went unquiet during it would be: the run did not count, and says
# so, rather than failing.
budget_wait_quiet() {
    budget_wait_lock_file=${4:-}
    if [ -n "$budget_wait_lock_file" ]; then
        budget_wait_governor=$("${here:?budget_wait_quiet needs env.sh}/scripts/stamp.sh" governor)
        budget_powersave "${budget_wait_governor#governor }" \
            || budget_void_exit "$1" "its CPU governor is not powersave, so it did not start: $budget_wait_governor"
    fi
    budget_wait_began=$(date +%s)
    budget_wait_last_said=""
    while :; do
        budget_waited=$(($(date +%s) - budget_wait_began))
        budget_wait_share=$("${here:?budget_wait_quiet needs env.sh}/scripts/stamp.sh" share-over "$budget_quiet_sample")
        if budget_quiet "$budget_wait_share" "$2"; then
            if [ -z "$budget_wait_lock_file" ]; then
                budget_share_said "$budget_wait_share" "$2" \
                    "over the $budget_quiet_sample s before the run started, after it waited $budget_waited s for a quiet host"
                return 0
            fi
            budget_wait_lock "$1" $(($3 - $(date +%s) + budget_wait_began)) "$budget_wait_lock_file"
            budget_waited=$(($(date +%s) - budget_wait_began))
            budget_wait_share=$("$here/scripts/stamp.sh" share-over "$budget_quiet_sample")
            if budget_quiet "$budget_wait_share" "$2"; then
                budget_share_said "$budget_wait_share" "$2" \
                    "over the $budget_quiet_sample s under $budget_wait_lock_file before the run started, after it waited $budget_waited s for a quiet host"
                return 0
            fi
            exec 9>&-
            budget_share_said "$budget_wait_share" "$2" \
                "over the $budget_quiet_sample s under $budget_wait_lock_file; the run let go of it and waits again, $budget_waited s of up to $3 s"
            budget_wait_last_said=$budget_waited
        fi
        if [ -z "$budget_wait_last_said" ]; then
            budget_share_said "$budget_wait_share" "$2" \
                "over $budget_quiet_sample s; the run waits up to $3 s for a quiet host before it starts"
            budget_wait_last_said=$budget_waited
        elif [ $((budget_waited - budget_wait_last_said)) -ge "$budget_wait_said" ]; then
            budget_share_said "$budget_wait_share" "$2" \
                "over the last $budget_quiet_sample s; the run still waits, $budget_waited s of up to $3 s"
            budget_wait_last_said=$budget_waited
        fi
        budget_waited=$(($(date +%s) - budget_wait_began))
        [ "$budget_waited" -lt "$3" ] \
            || budget_void_exit "$1" "other processes used more than $2 % of the machine's CPU when it last looked, after it waited $budget_waited s to start"
    done
}

# budget_wait_lock <what> <seconds left> <lock file>: budget_wait_quiet's take of the lock, exclusive
# and on descriptor 9. It waits for the builds and runs that hold the lock to let go of it, and says
# so, for no longer than the seconds left of the run's longest wait; a lock not free by then leaves
# the run void.
budget_wait_lock() {
    exec 9>> "$3"
    flock -x -n 9 && return 0
    echo "$1 waits for the builds and runs that hold $3 to let go of it, for up to $2 s"
    if [ "$2" -le 0 ] || ! flock -x -w "$2" 9; then
        budget_void_exit "$1" "$3 was not free within its longest wait to start"
    fi
}

# budget_stamp_end <stamp> <pid> <status> [<client log> <render path>]: ends a run's stamp for its
# verdict, when it has one, before anything else judges the run, <status> being the one the run would exit with. A
# run that drew names the GPU its client logged and the render path; a run that failed before its
# client named a GPU drew nothing it can name, and is stamped as headless, as is a run that names no
# client log. A stamp refused for an unknown CPU governor or power line, one that changed during the
# run among them, is the machine's doing, which the verdict weighs (budget_why_void), so the stamp
# still ends. Any other failure to end it is the run's own, an instrument failure, and ends the run:
# with <status> when the run failed already, and with 1 when it did not.
budget_stamp_end() {
    budget_stamp_status=$3
    if [ "$#" -ge 4 ] && { [ "$budget_stamp_status" -eq 0 ] || grep -qs '^gpu ' "$4"; }; then
        set -- "$1" "$2" draws "$4" "$5"
    else
        set -- "$1" "$2" headless
    fi
    "${here:?budget_stamp_end needs env.sh}/scripts/stamp.sh" end "$@" && return 0
    for budget_machine_part in governor power; do
        case $("$here/scripts/stamp.sh" part "$1" "$budget_machine_part") in
            unknown*) return 0 ;;
        esac
    done
    echo "the run could not end its stamp" >&2
    [ "$budget_stamp_status" -ne 0 ] || budget_stamp_status=1
    exit "$budget_stamp_status"
}

# budget_why_void <stamp> <others' limit in percent> <measured|unmeasured>: why a run whose stamp has
# ended is void, into budget_void_why, each reason after "; ", empty when it counts; it says the share
# and the governor it judged by. Void when the stamp does not hold (stamp.sh verify refuses an
# unknown governor or power line, one that changed during the run among them), or other processes'
# share passed the limit (budget_quiet); and, on a measured run only, when its governor is not
# powersave (budget_powersave). Which power profile and supply it ran on are recorded, not judged
# (B-AHDLGENGYCIIONZC).
budget_why_void() {
    budget_void_why=""
    if ! "${here:?budget_why_void needs env.sh}/scripts/stamp.sh" verify "$1"; then
        budget_void_why="; its stamp does not hold"
        return 0
    fi
    budget_share=$("$here/scripts/stamp.sh" share "$1")
    budget_share_said "$budget_share" "$2" "during the run"
    budget_quiet "$budget_share" "$2" \
        || budget_void_why="$budget_void_why; other processes used more than $2 % of the machine's CPU"
    budget_governor=$("$here/scripts/stamp.sh" part "$1" governor)
    echo "governor $budget_governor"
    [ "$3" != measured ] || budget_powersave "$budget_governor" \
        || budget_void_why="$budget_void_why; its CPU governor is not powersave"
}

# The runs that measure apart from the suite (budget_run_measures) are held to the same rules
# (D-I3IQ65MTM54VNXKW) by the limits mise.toml sets, TEST_OTHERS_PERCENT and
# TEST_QUIET_WAIT_SECONDS, which a bundle carries in its measure.env; such a run is measured when it
# holds MORK_MEASURE_LOCK exclusively, as a deploy's measurement does: bundle-run.sh takes the
# target's lock for it once the target is quiet (budget_run_wait, given the lock), before the run's
# script starts.

# budget_run_measures <run>: whether the run of that name measures, the one answer that decides
# whether it waits for a quiet host, is judged void, and has its stamp held by deploy.sh (the gate
# below): it is one of the measurements bundle-run.sh names and, when it draws (bundle-run.sh's
# drawn), is not drawn in software, as MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY asks (env.sh's
# display_needed), which measures nothing of the GPU. A run that does not measure, evidence such as
# doll-close among them, is neither waited for nor judged: its failure is its own, and it is never
# void. A name that is not one of bundle-run.sh's runs ends the caller (exit 2).
budget_run_measures() {
    "${here:?budget_run_measures needs env.sh}/scripts/bundle-run.sh" --list | grep -qxF -- "$1" \
        || { echo "budget_run_measures: '$1' is not one of bundle-run.sh's runs" >&2; exit 2; }
    "$here/scripts/bundle-run.sh" --measurements | grep -qxF -- "$1" || return 1
    [ -z "${MORK_DISPLAY:-}" ] && [ "${MORK_SOFTWARE_RENDER:-}" = 1 ] || return 0
    ! "$here/scripts/bundle-run.sh" --drawn | grep -qxF -- "$1"
}

# The gate, the one way a run of bundle-run.sh's waits and is judged, which the frame runs (frames.sh),
# ui-screen.sh, world.sh, bench.sh and play.sh's shot go through: budget_run_wait before its stamp
# begins, budget_run_verdict once its stamp has ended (budget_stamp_end) and its numbers are out,
# which also checks what a drawn run's client drew with (env.sh's renderer_needed). Each asks
# budget_run_measures by the run's name, so a run moved in or out of bundle-run.sh's lists moves its
# wait, its lock and its verdict together; and bundle-run.sh writes the same answer into the run's
# logs (budget_run_tell), by which deploy.sh holds them (budget_logs_hold). The runs that keep no
# stamp, pitch.sh and client-test.sh, measure nothing and meet the gate only in bundle-run.sh: their
# answer told, the lock taken without the wait. Each stamped script ends its server (env.sh's
# server_end) and its stamp whatever its client did, and is judged before its client's or its
# server's failure fails it, so that a measurement that did not hold reads as void.

# budget_run_wait <run> [<lock file>]: before the run's stamp begins. A run that measures
# (budget_run_measures) waits for a quiet host (budget_wait_quiet): given the lock, it takes it,
# measured, as bundle-run.sh does for a deploy's run; without it, a run that holds MORK_MEASURE_LOCK
# exclusively holds it as bundle-run.sh gave it, after its wait, and goes on at once, and any other
# waits without a lock, and is not measured. A run that measures nothing does not wait: given the
# lock, it takes it exclusively at once (budget_lock_exclusive), so that no measured run shares the
# machine with it, and it is never void.
budget_run_wait() {
    if ! budget_run_measures "$1"; then
        [ -z "${2:-}" ] || budget_lock_exclusive "$1" "$2"
        return 0
    fi
    if [ -z "${2:-}" ] && budget_measured "${MORK_MEASURE_LOCK:-}"; then return 0; fi
    budget_wait_quiet "$1" "${TEST_OTHERS_PERCENT:?TEST_OTHERS_PERCENT is set in mise.toml, and in a bundle}" \
        "${TEST_QUIET_WAIT_SECONDS:?TEST_QUIET_WAIT_SECONDS is set in mise.toml, and in a bundle}" ${2:+"$2"}
}

# budget_run_verdict <run> <stamp> <why> [<render path>]: once the run's stamp has ended and its
# numbers are out, before anything else fails it. A run that drew (a render path given) is refused
# first (exit 2) when its client drew on a real display with a software renderer, as the gpu line its
# stamp keeps says (env.sh's renderer_needed), measurement or evidence alike: such a run measures
# nothing, and running it again would not change that. A run that measures (budget_run_measures)
# ends void (budget_void_exit) for any reason budget_why_void finds, the governor's only on a
# measured run (MORK_MEASURE_LOCK held exclusively), for <why>, the run's own reason, empty for none,
# or, on a measured run that drew, for a compositor between its frames and the screen that its
# render path names (D-I3IQ65MTM54VNXKW); otherwise it returns, and counts. A run that measures
# nothing is not judged, and says any such reason it has.
budget_run_verdict() {
    if [ -n "${4:-}" ]; then
        budget_run_gpu=$("${here:?budget_run_verdict needs env.sh}/scripts/stamp.sh" part "$2" gpu)
        renderer_needed "$1" "$budget_run_gpu"
    fi
    budget_run_why=$3
    budget_run_measured=unmeasured
    if budget_measured "${MORK_MEASURE_LOCK:-}"; then
        budget_run_measured=measured
        case "${4:-}" in
            *"compositor on"*) budget_run_why="${budget_run_why:+$budget_run_why; }a compositor ran on the measured display" ;;
        esac
    fi
    if ! budget_run_measures "$1"; then
        [ -z "$budget_run_why" ] || echo "$1 is not judged, as it measures nothing: $budget_run_why"
        return 0
    fi
    [ "$budget_run_measured" = unmeasured ] || echo "the run held $MORK_MEASURE_LOCK exclusively"
    budget_why_void "$2" "${TEST_OTHERS_PERCENT:?TEST_OTHERS_PERCENT is set in mise.toml, and in a bundle}" \
        "$budget_run_measured"
    [ -z "$budget_run_why" ] || budget_void_why="$budget_void_why; $budget_run_why"
    [ -z "$budget_void_why" ] || budget_void_exit "$1" "${budget_void_why#; }"
}

# The file in a run's logs that holds budget_run_measures' answer for it, as the machine that ran it
# gave it: `<run> measures`, or `<run> measures nothing`.
budget_answer_file=measures

# budget_run_tell <run> <logs folder>: writes the answer into the run's logs (budget_answer_file), as
# bundle-run.sh does before the run waits, so that deploy.sh, on another machine, whose environment is
# not the run's (MORK_DEPLOY_ENV), reads the target's answer rather than work out its own.
budget_run_tell() {
    if budget_run_measures "$1"; then
        echo "$1 measures"
    else
        echo "$1 measures nothing"
    fi > "$2/$budget_answer_file"
}

# budget_logs_hold <logs folder> <run>: whether the run's logs, brought back from where it ran, hold
# what its answer asks of them: they hold only when every stamp under the folder verifies and there
# is one (stamp.sh verify-folder), unless the answer, exactly, is that this run measures nothing.
# Logs with no answer, or another's, are held to the stamp: a run that did not say it measures
# nothing is not let off it.
budget_logs_hold() {
    case $(cat "$1/$budget_answer_file" 2> /dev/null) in
        "$2 measures nothing") return 0 ;;
        "$2 measures") ;;
        *) echo "the logs in $1 do not say whether $2 measures, so they are held to a measurement's stamp" >&2 ;;
    esac
    "${here:?budget_logs_hold needs env.sh}/scripts/stamp.sh" verify-folder "$1"
}

# budget_judge <what> <limit in seconds> <stamp> <others' limit in percent> <lock file> <status>: the
# suite's judgement of its run off CI (D-4DCUEZRCVRYPM5K4) on any exit but one by a signal, given
# the status the run would exit with; it exits with the verdict. Only a run that held the lock
# exclusively is measured. One that is not and passed says on one line that its time is not judged
# and how to have it judged; any that is not leaves its exit to its tests. A measured run counts
# when its stamp holds (stamp.sh verify refuses an unknown governor or power line, one that changed
# during the run among them), keeps to budget_powersave and keeps to budget_quiet; which power
# profile and supply it ran on are recorded, not judged (B-AHDLGENGYCIIONZC); it then fails as its
# tests did, saying that its failure counts, or passes or fails on its time. One that misses any is
# void (budget_void_exit), a failed one too, whose failure is then not judged. The lock is checked
# here, not read from the stamp, as only the run's own process tree can tell who holds it.
budget_judge() {
    budget_status=$6
    if [ "$budget_status" -eq 0 ]; then
        budget_took "$1" "$budget_spent" "$2"
        if [ -z "$5" ]; then
            echo "time not judged: not run under a measurement lock exclusively, as MORK_MEASURE_LOCK names none on this host; for a judged run: name it in the host's mise config, then mise run test --measured"
            exit 0
        fi
        if ! budget_measured "$5"; then
            echo "time not judged: not run under $5 exclusively; for a judged run: mise run test --measured"
            exit 0
        fi
    else
        budget_measured "$5" || exit "$budget_status"
    fi
    echo "the run held $5 exclusively"
    budget_why_void "$3" "$4" measured
    if [ -n "$budget_void_why" ]; then
        [ "$budget_status" -eq 0 ] \
            || budget_void_why="$budget_void_why, so its failure (exit $budget_status) is not judged"
        budget_void_exit "$1" "${budget_void_why#; }"
    fi
    if [ "$budget_status" -ne 0 ]; then
        echo "$1 counts, and failed (exit $budget_status)"
        exit "$budget_status"
    fi
    budget_over "$1" "$budget_spent" "$2"
    exit 0
}
