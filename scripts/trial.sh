#!/usr/bin/env bash
# A trial, `trial.sh <actors|view|players>`: finds where this machine stops holding the budgets as one
# load grows (slice/limits). The harness walks the trial's rungs (tools/harness/trials.json), each rung
# run the run that exists today for that load (crowd.sh at the rung's count, frame-unsynced.sh on
# trial-view-<m>, world.sh's players_limit with MORK_TRIAL_PLAYERS), in a folder of its own, and writes
# the one report: $run_dir/trials/<trial>/report.json and report.md, beside rungs/<value>-<run>/. Each
# rung run waits for a quiet host and is judged void by its own gate (budget.sh); under deploy the
# trial's run holds the measurement lock for the whole trial, so its rung runs find themselves measured
# and go on at once. Exits 3 when a rung was void three times in a row, 1 when one failed.
# However it ended, it then rewrites the results archive, $out/trials-<host>-<name>.tar.gz, <name>
# being the build's stamp name: every trial's results under $run_dir/trials, and the bundle's
# provenance where it runs from a bundle, which the owner sends back from their machine and the
# reference machine holds by `harness trial hold` (the limits slice's DESIGN.md, Packaging). It says
# the archive's path and size, as bundle-archive.sh says the bundle's: the size moves with the rung
# runs the trials made.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"
[ $# -eq 1 ] || { echo "usage: trial.sh <actors|view|players>" >&2; exit 2; }
# A drawn trial with no display is refused before its first rung, not by each rung in turn.
budget_run_display "trial-$1"

status=0
harness trial run "$1" "$run_dir/trials/$1" || status=$?

# The build's name: the bundle's provenance names the binaries that ran; a checkout's own identity
# names what its build announced.
set -- -C "$run_dir" trials
if [ -f "$here/provenance" ]; then
    name=$(harness stamp part "$here/provenance" name)
    set -- "$@" -C "$here" provenance
else
    name=$(harness stamp identity | harness stamp part - name)
fi
archive=$out/trials-$(uname -n)-$name.tar.gz
# The folders a run's players and servers keep their keys in stay out, as deploy leaves them behind
# (deploy.sh); the archive is written whole, then put in place, so no half of one is ever sent.
tar --exclude='*-data' --exclude='*-player' -czf "$archive.part" "$@"
mv -f -- "$archive.part" "$archive"
echo "trial: results archive $archive ($(du -h "$archive" | cut -f1))"
exit "$status"
