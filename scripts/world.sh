#!/bin/sh
# Runs the world scenarios from the optimised build, one at a time so that they do not share the
# machine: the budgets they assert are the release ones, measured where the run happens.
# `world.sh`; the scenarios print the figures they judge, which land in the run's log.
set -eu
. "$(dirname "$0")/env.sh"
mkdir -p "$run_dir"

# The test binary was built elsewhere, so the content is where this checkout has it.
MORK_CONTENT=$here/content
export MORK_CONTENT

log=$run_dir/world.log
status=0
"$(variant_dir linux)/world-test" --nocapture --test-threads 1 > "$log" 2>&1 || status=$?
cat "$log"
exit "$status"
