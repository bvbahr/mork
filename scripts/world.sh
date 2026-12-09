#!/bin/sh
# Runs the world scenarios from the optimised build, one at a time so that they do not share the
# machine: the budgets they assert are the release ones, measured where the run happens.
# `world.sh [world-test arguments...]`: the arguments go to the test binary after its own, so that a
# run may name the scenarios it runs, and `--ignored players_limit` runs the players trial's rung,
# whose count MORK_TRIAL_PLAYERS gives. The scenarios print the figures they judge, which are reported
# under the run's stamp. The run measures, so it waits for a quiet host first and is void (exit 3) by
# the void rule's limits (budget.sh, B-AHDLGENGYCIIONZC).
# The binary runs as one process, so a panic, which aborts it, ends the scenarios after it too: the
# log names the first failure only, and a run after its fix may find the next.
set -eu
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"
mkdir -p "$run_dir"
budget_run_wait world
stamp=$run_dir/world.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ \
    "$(client_identity linux)" "$(server_identity linux)" "$(world_identity linux)"

# The test binary was built elsewhere, so the content is where this checkout has it compiled.
MORK_CONTENT=$(content_dir base)
export MORK_CONTENT

log=$run_dir/world.log
status=0
"$(variant_dir linux)/world-test" --nocapture --test-threads 1 "$@" > "$log" 2>&1 || status=$?
# The numbers are reported only under a complete stamp.
"$here/scripts/stamp.sh" end "$stamp" $$ headless
cat "$stamp"
cat "$log"
# A run that is void is void whatever its scenarios did: a failure on a busy host is not judged.
budget_run_verdict world "$stamp" ""
exit "$status"
