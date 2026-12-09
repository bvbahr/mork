#!/usr/bin/env bash
# Runs one named measurement or check from inside a bundle: `bundle-run.sh <run> [args]`, or
# `bundle-run.sh --list` for the names, `--measurements` for the ones that are measurements, whose
# stamp deploy verifies (`harness stamp`), `--drawn` for the measurements that draw. The lists below are where
# the runs are named.
# Its logs and shots land under out/ of the bundle, where deploy.sh collects them.
# Given a lock as MORK_MEASURE_LOCK, as deploy gives the target's, a measurement waits for a quiet
# machine without the lock, then takes it exclusively itself (budget.sh's budget_run_wait), and its
# script holds it on the descriptor it inherits, finds itself measured and does not wait again. A run
# that measures nothing (budget_run_measures), evidence or a measurement drawn in software, takes the
# lock exclusively without the wait (budget_lock_exclusive), so that no measured run shares the
# machine with it, and is never void.
set -euo pipefail
shopt -s inherit_errexit
here=$(cd "$(dirname "$0")/.." && pwd)

runs="bench frame frame-unsynced crowd doll-close doll-grounded pitch dig ui-screen shot client-test world"
# doll-close, doll-grounded and pitch are evidence of the doll (its assembly, gait and pitch; its size against the
# world), not measurements.
measurements="bench frame frame-unsynced crowd dig ui-screen shot world"
# The measurements that draw: MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY draws them in software, and
# without either they are refused (env.sh's display_needed).
drawn="frame frame-unsynced crowd dig ui-screen shot"
# shellcheck disable=SC2086 # the lists are words
case "${1:-}" in
    --list) printf '%s\n' $runs; exit 0 ;;
    --measurements) printf '%s\n' $measurements; exit 0 ;;
    --drawn) printf '%s\n' $drawn; exit 0 ;;
esac

# The bundle runs its own binaries and writes under itself, whatever the caller's environment says.
MORK_OUT=$here/out
export MORK_OUT
unset CARGO_TARGET_DIR
# The bundle's paths, its harness among them, which the run scripts reach through env.sh as well.
. "$here/scripts/env.sh"
. "$here/scripts/budget.sh"
# The void rule's limits as the bundle was built with them (bundle.sh writes them from mise.toml), so
# that a run here judges by them as a checkout's run does (`harness run-verdict`).
set -a
# shellcheck source=/dev/null # written by bundle.sh
. "$here/measure.env"
set +a
# The crash scenario must not leave a core file on the machine.
ulimit -c 0

run=${1:?usage: bundle-run.sh <run> [args]; bundle-run.sh --list names the runs}
shift

case " $runs " in
    *" $run "*) ;;
    *) echo "bundle-run: unknown run '$run'; bundle-run.sh --list names the runs" >&2; exit 2 ;;
esac

no_arguments() { [ "$#" -eq 0 ] || { echo "bundle-run: $run takes no arguments" >&2; exit 2; }; }

case "$run" in
    bench) script=bench.sh ;;
    frame) script=frame.sh ;;
    frame-unsynced) script=frame-unsynced.sh ;;
    crowd) script=crowd.sh ;;
    doll-close) no_arguments "$@"; script=doll-close.sh ;;
    doll-grounded) no_arguments "$@"; script=doll-grounded.sh ;;
    pitch) no_arguments "$@"; script=pitch.sh ;;
    dig) script=dig.sh ;;
    ui-screen) script=ui-screen.sh ;;
    shot) no_arguments "$@"; script=play.sh; set -- "$MORK_OUT/shots/visit.png" ;;
    client-test) no_arguments "$@"; script=client-test.sh; set -- linux ;;
    world) script=world.sh ;;
esac

# The folder a void at the wait leaves its stamp's reason in, where deploy.sh looks for it.
mkdir -p "$MORK_OUT/run"
if [ -n "${MORK_MEASURE_LOCK:-}" ]; then
    if budget_run_measures "$run"; then
        budget_run_wait "$run" "$MORK_MEASURE_LOCK"
    else
        budget_lock_exclusive "$run" "$MORK_MEASURE_LOCK"
    fi
fi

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
