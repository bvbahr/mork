# shellcheck shell=sh
# Sourced by check.sh and test.sh, which run named steps: prints what each took, and fails the whole
# run when its counted steps overran the time budget, so a slow suite is a failure to fix rather
# than a habit. The suite's time is judged only on a measured run, and one whose conditions make its
# time mean nothing is void instead (budget_judge). stamp-test.sh sources it to prove that judgement.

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

# budget_lock_held <lock file>: how the run holds the lock: exclusive, shared or none. The flock(1)
# that took it started the run, so the lock is one that /proc/locks lists for the file under the pid
# of this shell or of one of its ancestors; a waiting request is listed after an arrow, and holds
# nothing. A lock taken by a flock(1) that has since exited, as `exec 9> <file>; flock 9` takes it in
# the caller's shell, is listed under that flock's pid, so it reads as none. /proc/locks names the
# file by the device of its file system and its inode: the device stat reports is that one on ext4,
# where rob1 keeps the lock, but not on a btrfs subvolume, where every lock would read as none.
budget_lock_held() {
    budget_lock_file=$(stat -L -c '%Hd %Ld %i' "$1" 2> /dev/null | awk '{ printf "%02x:%02x:%s", $1, $2, $3 }')
    [ -n "$budget_lock_file" ] || { echo none; return; }
    budget_lock_pids="" budget_lock_pid=$$
    while [ "$budget_lock_pid" -gt 1 ]; do
        budget_lock_pids="$budget_lock_pids $budget_lock_pid"
        # The fields after the command name, which may hold spaces, are the state and the parent.
        budget_lock_pid=$(awk '{ sub(/^.*\) /, ""); print $2 }' "/proc/$budget_lock_pid/stat")
    done
    awk -v file="$budget_lock_file" -v pids="$budget_lock_pids" '
        BEGIN { split(pids, list, " "); for (i in list) ours[list[i]] = 1; held = "none" }
        $2 == "FLOCK" && $6 == file && ($5 in ours) { held = ($4 == "WRITE" || held == "exclusive") ? "exclusive" : "shared" }
        END { print held }' /proc/locks
}

# budget_judge <what> <limit in seconds> <stamp> <others' limit in percent> <lock file>: the suite's
# judgement of its run off CI (D-4DCUEZRCVRYPM5K4). Only a run that held the lock exclusively is
# measured; any other says on one line that its time is not judged and how to have it judged, and
# leaves its exit to its tests, which passed if it got here. A measured run counts when its stamp
# holds (stamp.sh verify refuses an unknown governor), names powersave, the governor budgets are
# judged on (D-CBCY4M2MH23FPM7A), and shows that other processes used at most their limit of the
# machine's CPU; it then passes or fails on its time. One that misses any is void, whatever its
# time: it says why on a line of its own and exits with budget_void. That line goes to stdout beside
# the lines it judges, as a verdict on the run, not an error: the tests passed. The lock is checked
# here, not read from the stamp, as only the run's own process tree can tell who holds it.
budget_judge() {
    budget_took "$1" "$budget_spent" "$2"
    if [ -z "$5" ]; then
        echo "time not judged: not run under a measurement lock exclusively, as MORK_MEASURE_LOCK names none on this host; for a judged run: name it in the host's mise config, then flock -x <that file> mise run test"
        return 0
    fi
    if [ "$(budget_lock_held "$5")" != exclusive ]; then
        echo "time not judged: not run under $5 exclusively; for a judged run: flock -x $5 mise run test"
        return 0
    fi
    echo "the run held $5 exclusively"
    budget_void_why=""
    if "${here:?budget_judge needs env.sh}/scripts/stamp.sh" verify "$3"; then
        budget_share=$("$here/scripts/stamp.sh" share "$3")
        awk -v share="$budget_share" -v limit="$4" 'BEGIN {
            printf "other processes used %.1f %% of the machine'"'"'s CPU during the run; a run counts with at most %s %%\n", share, limit
            exit !(share + 0 > limit + 0) }' \
            && budget_void_why="$budget_void_why; other processes used more than $4 % of the machine's CPU"
        budget_governor=$("$here/scripts/stamp.sh" part "$3" governor)
        echo "governor $budget_governor"
        [ "$budget_governor" = powersave ] || budget_void_why="$budget_void_why; its CPU governor is not powersave"
    else
        budget_void_why="$budget_void_why; its stamp does not hold"
    fi
    if [ -n "$budget_void_why" ]; then
        echo "$1 is void, neither pass nor fail: ${budget_void_why#; }; run it again"
        exit "$budget_void"
    fi
    budget_over "$1" "$budget_spent" "$2"
}
