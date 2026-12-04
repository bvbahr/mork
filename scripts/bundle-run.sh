#!/bin/sh
# Runs one named measurement or check from inside a bundle: `bundle-run.sh <run> [args]`, or
# `bundle-run.sh --list` for the names, `--measurements` for the ones that are measurements and so
# carry a stamp (stamp.sh). The case below is the one list of runs, the measurements marked.
# Its logs and shots land under out/ of the bundle, where deploy.sh collects them.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)

# The names are the labels of the case below.
case "${1:-}" in
    --list) sed -n 's/^    \([a-z][a-z-]*\)) .*/\1/p' "$0"; exit 0 ;;
    --measurements) sed -n 's/^    \([a-z][a-z-]*\)) .*# measurement$/\1/p' "$0"; exit 0 ;;
esac

# The bundle runs its own binaries and writes under itself, whatever the caller's environment says.
MORK_OUT=$here/out
export MORK_OUT
unset CARGO_TARGET_DIR
# The crash scenario must not leave a core file on the machine.
# shellcheck disable=SC3045 # every sh that has run it, dash included, knows -c
ulimit -c 0

run=${1:?usage: bundle-run.sh <run> [args]; bundle-run.sh --list names the runs}
shift

no_arguments() { [ "$#" -eq 0 ] || { echo "bundle-run: $run takes no arguments" >&2; exit 2; }; }

case "$run" in
    bench) script=bench.sh ;; # measurement
    shot) no_arguments "$@"; script=play.sh; set -- "$MORK_OUT/shots/visit.png" ;; # measurement
    client-test) no_arguments "$@"; script=client-test.sh; set -- linux ;;
    *) echo "bundle-run: unknown run '$run'; bundle-run.sh --list names the runs" >&2; exit 2 ;;
esac

# kill_tree <pid>: the process and everything below it, children first. The scripts start their
# servers under timeout, which moves them to a process group of their own that a hangup misses.
# shellcheck disable=SC2329 # called by the trap
kill_tree() {
    for child in $(pgrep -P "$1"); do kill_tree "$child"; done
    kill "$1" 2> /dev/null || true
}

# When the connection that started the run drops, or the run is interrupted, nothing is left running.
"$here/scripts/$script" "$@" &
child=$!
trap 'kill_tree "$child"; exit 129' HUP INT TERM
status=0
wait "$child" || status=$?
exit "$status"
