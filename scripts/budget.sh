# shellcheck shell=sh
# Sourced by check.sh and test.sh: runs named steps, prints what each took, and fails the whole
# run when its counted steps overran the time budget, so a slow suite is a failure to fix rather
# than a habit.

budget_spent=0

# run_step <counted: yes|no> <name> <command...>
run_step() {
    counted=$1 name=$2
    shift 2
    began=$(date +%s)
    echo "--- $name"
    "$@"
    took=$(($(date +%s) - began))
    echo "--- $name: $took s"
    [ "$counted" = no ] || budget_spent=$((budget_spent + took))
}

# step <name> <command...>: counts against the budget.
step() { run_step yes "$@"; }

# prepare <name> <command...>: builds what the steps need. A cold cache makes it slow for reasons
# that have nothing to do with how fast the suite is, so the budget does not count it.
prepare() { run_step no "$@"; }

# budget_finish <what> <limit in seconds>
budget_finish() {
    echo "$1 took $budget_spent s of its $2 s budget"
    if [ "$budget_spent" -gt "$2" ]; then
        echo "$1 is over its budget; make it faster, or raise the budget in mise.toml on purpose" >&2
        exit 1
    fi
}
