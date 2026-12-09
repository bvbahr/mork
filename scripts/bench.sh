#!/bin/sh
# Measures one long visit: the server's tick and bandwidth counters and the client's link counters.
# `bench.sh [ticks]`. It reports, under the run's stamp; the budgets that would judge the numbers are
# not set yet. When it measures, as budget.sh's budget_run_measures says by its name, it waits for a
# quiet host first and is void (exit 3) by the void rule's limits (budget.sh's gate, budget_run_wait
# and budget_run_verdict; B-AHDLGENGYCIIONZC).
set -eu
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"
ticks=${1:-400}
mkdir -p "$run_dir"
cd "$here"
budget_run_wait bench
stamp=$run_dir/bench.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

log=$run_dir/bench-server.log
server_start "$log" 120

client_log=$run_dir/bench-client.log
player=$(player_folder "$client_log")
"$(client_binary linux)" --content "$(content_dir base)" --player "$player" --ticks "$ticks" "$address" > "$client_log" || { cat "$client_log" >&2; exit 1; }
wait "$server_pid"
# The numbers are reported only under a stamp, which is ended for the verdict whatever the machine
# did meanwhile: a governor or power line that changed voids the run, rather than failing it.
budget_stamp_end "$stamp" $$ 0
cat "$stamp"
grep -E '^(heard|link)' "$client_log"
echo "server:"
grep -v '^listening ' "$log"
budget_run_verdict bench "$stamp" ""
