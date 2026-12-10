#!/usr/bin/env bash
# Measures one long visit: the server's tick and bandwidth counters and the client's link counters.
# `bench.sh [ticks]`. It reports, under the run's stamp; the budgets that would judge the numbers are
# not set yet. When it measures, as budget.sh's budget_run_measures says by its name, it waits for a
# quiet host first and is void (exit 3) by the void rule's limits (budget.sh's gate, budget_run_wait
# and budget_run_verdict; D-RU5OXNOXJ2EKDEIZ).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"
ticks=${1:-400}
mkdir -p "$run_dir"
cd "$here"
budget_run_wait bench
stamp=$run_dir/bench.stamp
harness stamp begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

log=$run_dir/bench-server.log
server_start "$log" 120

client_log=$run_dir/bench-client.log
player=$(player_folder "$client_log")
status=0
"$(client_binary linux)" --content "$(content_dir base)" --player "$player" --ticks "$ticks" "$address" > "$client_log" || status=$?
server_end "$status"
run_status=$status
[ "$server_status" -eq 0 ] || run_status=$server_status
# The numbers are reported only under a stamp, which is ended for the verdict whatever the machine
# did meanwhile, and the run is judged void before anything fails it, as a frame run is
# (frames_judge): a governor or power line that changed, or a loaded host, voids the run whatever its
# client or server did.
harness stamp-end "$stamp" $$ "$run_status" || exit $?
cat "$stamp"
grep -E '^(heard|link)' "$client_log" || true
echo "server:"
grep -v '^listening ' "$log" || true
budget_run_verdict bench "$stamp" ""
[ "$status" -eq 0 ] || { cat "$client_log" >&2; exit "$status"; }
[ "$server_status" -eq 0 ] || { echo "the server ended with status $server_status" >&2; exit "$server_status"; }
