# shellcheck shell=sh
# Sourced by check.sh and test.sh: runs named steps, prints what each took, and fails the whole
# run when its counted steps overran the time budget, so a slow suite is a failure to fix rather
# than a habit.

# Every counted step, and of those the ones a host's speed does not decide (not drawn ones).
budget_spent=0
budget_spent_undrawn=0

# run_step <kind: build|test|drawn> <name> <command...>
run_step() {
    kind=$1 name=$2
    shift 2
    began=$(date +%s)
    echo "--- $name"
    "$@"
    took=$(($(date +%s) - began))
    echo "--- $name: $took s"
    [ "$kind" = build ] || budget_spent=$((budget_spent + took))
    [ "$kind" != test ] || budget_spent_undrawn=$((budget_spent_undrawn + took))
}

# step <name> <command...>: counts against the budget wherever it runs.
step() { run_step test "$@"; }

# drawn <name> <command...>: a step whose windows a software rasteriser draws under a virtual X
# server. Its time follows the host's CPU more than the suite's size, so it counts against a budget
# held on a known machine (budget_spent) and not against one held on a shared runner
# (budget_spent_undrawn).
drawn() { run_step drawn "$@"; }

# prepare <name> <command...>: builds what the steps need. A cold cache makes it slow for reasons
# that have nothing to do with how fast the suite is, so the budget does not count it.
prepare() { run_step build "$@"; }

# budget_hold <what> <seconds spent> <limit in seconds>
budget_hold() {
    echo "$1 took $2 s of its $3 s budget"
    if [ "$2" -gt "$3" ]; then
        echo "$1 is over its budget; make it faster, or raise the budget in mise.toml on purpose" >&2
        exit 1
    fi
}

# budget_finish <what> <limit in seconds>: holds every counted step to the limit.
budget_finish() { budget_hold "$1" "$budget_spent" "$2"; }

