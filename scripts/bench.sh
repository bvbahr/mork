#!/usr/bin/env bash
# Measures one long visit: the server's tick and bandwidth counters and the client's link counters.
# `bench.sh [ticks]`. It reports, under the run's stamp; the budgets that would judge the numbers are
# not set yet.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
ticks=${1:-400}
mkdir -p "$run_dir"
cd "$here"
stamp=$run_dir/bench.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

log=$run_dir/bench-server.log
server_start "$log" 120

client_log=$run_dir/bench-client.log
player=$(player_folder "$client_log")
"$(client_binary linux)" --content "$(content_dir base)" --player "$player" --ticks "$ticks" "$address" > "$client_log" || { cat "$client_log" >&2; exit 1; }
wait "$server_pid"
# The numbers are reported only under a complete stamp.
"$here/scripts/stamp.sh" end "$stamp" $$ headless
cat "$stamp"
grep -E '^(heard|link)' "$client_log"
echo "server:"
grep -v '^listening ' "$log"
