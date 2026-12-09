#!/bin/sh
# Runs the world scenarios from the optimised build, one at a time so that they do not share the
# machine: the budgets they assert are the release ones, measured where the run happens. In a
# checkout, `build.sh linux --bundle` builds them.
# `world.sh`; the scenarios print the figures they judge, which are reported under the run's stamp.
# The binary runs as one process, so a panic, which aborts it, ends the scenarios after it too: the
# log names the first failure only, and a run after its fix may find the next.
set -eu
. "$(dirname "$0")/env.sh"
# The optimised scenarios are built only for the bundle, so a checkout's build may have left none,
# or one from an earlier build, whose identity that build removed.
[ -s "$(world_identity linux)" ] \
    || { echo "world: no optimised scenarios from the current build; \`build.sh linux --bundle\` builds them" >&2; exit 1; }
mkdir -p "$run_dir"
stamp=$run_dir/world.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ \
    "$(client_identity linux)" "$(server_identity linux)" "$(world_identity linux)"

# The test binary was built elsewhere, so the content is where this checkout has it compiled.
MORK_CONTENT=$(content_dir base)
export MORK_CONTENT

log=$run_dir/world.log
status=0
"$(variant_dir linux)/world-test" --nocapture --test-threads 1 > "$log" 2>&1 || status=$?
# The numbers are reported only under a complete stamp.
"$here/scripts/stamp.sh" end "$stamp" $$ headless
cat "$stamp"
cat "$log"
exit "$status"
