# shellcheck shell=sh
# Sourced by check.sh and test.sh: runs named steps, prints what each took, and fails the whole
# run when it overran its time budget, so a slow suite is a failure to fix rather than a habit.

budget_started=$(date +%s)

# step <name> <command...>
step() {
    name=$1
    shift
    began=$(date +%s)
    echo "--- $name"
    "$@"
    echo "--- $name: $(($(date +%s) - began)) s"
}

# budget_finish <what> <limit in seconds>
budget_finish() {
    elapsed=$(($(date +%s) - budget_started))
    echo "$1 took $elapsed s of its $2 s budget"
    if [ "$elapsed" -gt "$2" ]; then
        echo "$1 is over its budget; make it faster, or raise the budget in mise.toml on purpose" >&2
        exit 1
    fi
}
