#!/usr/bin/env bash
# Runs the world tests (server/tests/world.rs) from the optimised build, one at a time so that they
# do not share the machine. They assert no budget: they print their figures, which are reported
# under the run's stamp, and the measured scenarios (scenarios.sh, which runs `scenario::world`
# through here) judge those by trials.json's budgets. In a checkout, `build.sh linux --bundle` builds
# them.
# `world.sh [world-test arguments...]`: the arguments go to the test binary after its own, so that a
# run may name the tests it runs, `--ignored --exact scenario::world` the world scenario,
# `--ignored players_limit` the players trial's rung, whose count MORK_TRIAL_PLAYERS gives,
# `--ignored --exact mesh_job::bench` times the mesh job alone over a fixed set of chunks,
# `--ignored --exact frame_boundary::bench` the frame's boundary alone, `--ignored --exact
# actors_pump::bench` the actors' pump alone over the actors trial's crowd, `--ignored --exact
# actors_pump::counted` the same with the thread's cycles and instructions counted, `--ignored --exact
# cone_query::bench` the flashlight's sim query alone over a fixed set of points, `--ignored --exact
# herd_unfold::bench` the herd unfolding pass alone, `--ignored --exact facet_sweep::bench` the
# sweeps of a body's box on faceted ground, `--ignored --exact facet_step::bench` a body's whole
# step on faceted ground beside today's, `--ignored --exact heap::bench` the client's counting
# allocator, and `--ignored --exact map_squares::bench` the world map's costliest squares handed out
# at each pace beside chunk generation. With `--ignored --exact scenario::world`,
# MORK_WORLD_ALONE names one group of its phases to run alone (world.rs's `ALONE`, including
# `hordes`). When it measures, as budget.sh's budget_run_measures says by its name, it waits for a
# quiet host first and is void (exit 3) by the void rule's limits (budget.sh's gate, budget_run_wait
# and budget_run_verdict; D-V5L3RY3OGNJDL3DT).
# The binary runs as one process, so a panic, which aborts it, ends the tests after it too: the log
# names the first failure only, and a run after its fix may find the next.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"
# The optimised world tests are built only for the bundle, so a checkout's build may have left none,
# or one from an earlier build, whose identity that build removed. Said before the wait for a quiet
# host, which a run that cannot start need not hold.
[ -s "$(world_identity linux)" ] \
    || { echo "world: no optimised world tests from the current build; \`build.sh linux --bundle\` builds them" >&2; exit 1; }
# The test binary was built elsewhere, so the content is where this checkout has it compiled; a set
# that is not there ends the run before its stamp begins, which only its verdict follows.
MORK_CONTENT=$(content_dir base)
export MORK_CONTENT
mkdir -p "$run_dir"
budget_run_wait world
stamp=$run_dir/world.stamp
harness stamp begin "$stamp" release $$ \
    "$(client_identity linux)" "$(server_identity linux)" "$(world_identity linux)"

log=$run_dir/world.log
status=0
# Each line a test prints starts its own line in the log (libtest_lines); pipefail keeps the
# binary's failure as the status.
"$(variant_dir linux)/world-test" --nocapture --test-threads 1 "$@" 2>&1 | libtest_lines > "$log" || status=$?
# The log goes out first, so that a failed test shows even when the stamp cannot end. The
# numbers are reported with the stamp, which is ended for the verdict whatever the machine did
# meanwhile: a governor or power line that changed voids the run, rather than failing it.
cat "$log" || true
harness stamp-end "$stamp" $$ "$status" || exit $?
cat "$stamp"
# A run that is void is void whatever its tests did: a failure on a busy host is not judged.
budget_run_verdict world "$stamp" ""
exit "$status"
