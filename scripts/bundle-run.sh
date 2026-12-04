#!/bin/sh
# Runs one named measurement or check from inside a bundle: `bundle-run.sh <run> [args]`, or
# `bundle-run.sh --list` for the names. The case below is the one list of runs.
# Its logs and shots land under out/ of the bundle, where deploy.sh collects them.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)

# The names are the labels of the case below.
if [ "${1:-}" = --list ]; then
    sed -n 's/^    \([a-z][a-z-]*\)) .*/\1/p' "$0"
    exit 0
fi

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
    bench) exec "$here/scripts/bench.sh" "$@" ;;
    shot) no_arguments "$@"; exec "$here/scripts/play.sh" "$MORK_OUT/shots/visit.png" ;;
    client-test) no_arguments "$@"; exec "$here/scripts/client-test.sh" linux ;;
    *) echo "bundle-run: unknown run '$run'; bundle-run.sh --list names the runs" >&2; exit 2 ;;
esac
