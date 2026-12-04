#!/bin/sh
# Measures one long visit: the server's tick and bandwidth counters and the client's link counters.
# `bench.sh [ticks]`. It reports, under the run's stamp; the budgets that would judge the numbers are
# not set yet.
set -eu
. "$(dirname "$0")/env.sh"
ticks=${1:-400}
mkdir -p "$run_dir"
cd "$here"
stamp=$run_dir/bench.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

log=$run_dir/bench-server.log
timeout 120 "$(server_binary linux)" --listen 127.0.0.1:0 --sessions 1 > "$log" 2>&1 &
server_pid=$!
trap 'kill "$server_pid" 2> /dev/null || true' EXIT
address=""
for _ in $(seq 100); do
    address=$(awk '/^listening /{print $2}' "$log")
    [ -n "$address" ] && break
    sleep 0.1
done
[ -n "$address" ] || { echo "bench: the server did not start" >&2; cat "$log" >&2; exit 1; }

client_log=$run_dir/bench-client.log
"$(client_binary linux)" --ticks "$ticks" "$address" > "$client_log" || { cat "$client_log" >&2; exit 1; }
wait "$server_pid"
# The numbers are reported only under a complete stamp.
"$here/scripts/stamp.sh" end "$stamp" $$ headless
cat "$stamp"
grep -E '^(heard|link)' "$client_log"
echo "server:"
grep -v '^listening ' "$log"
