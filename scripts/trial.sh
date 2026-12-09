#!/usr/bin/env bash
# A trial, `trial.sh <actors|view|players>`: finds where this machine stops holding the budgets as one
# load grows (slice/limits). The harness walks the trial's rungs (tools/harness/trials.json), each rung
# run the run that exists today for that load (crowd.sh at the rung's count, frame-unsynced.sh on
# trial-view-<m>, world.sh's players_limit with MORK_TRIAL_PLAYERS), in a folder of its own, and writes
# the one report: $run_dir/trials/<trial>/report.json and report.md, beside rungs/<value>-<run>/. Each
# rung run waits for a quiet host and is judged void by its own gate (budget.sh); under deploy the
# trial's run holds the measurement lock for the whole trial, so its rung runs find themselves measured
# and go on at once. Exits 3 when a rung was void three times in a row, 1 when one failed.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
[ $# -eq 1 ] || { echo "usage: trial.sh <actors|view|players>" >&2; exit 2; }
harness trial run "$1" "$run_dir/trials/$1"
