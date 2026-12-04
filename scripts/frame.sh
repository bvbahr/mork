#!/bin/sh
# The standing frame scenario: one long visit in the windowed client, which reports what the frame
# budgets (D-CBCY4M2MH23FPM7A) are judged on. `frame.sh [ticks]`. It reports, under the run's stamp,
# the GPU and CPU time of the frames, the client's memory at each block's freeze and its wall-time
# marks. It draws what the client draws today, so it measures the instruments as much as the frames.
set -eu
. "$(dirname "$0")/env.sh"
# Enough frames at any refresh rate for the 99th percentile to rest on more than a handful.
ticks=${1:-600}
mkdir -p "$run_dir"
cd "$here"
stamp=$run_dir/frame.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

server_start "$run_dir/frame-server.log" 120

client_log=$run_dir/frame-client.log
# The visit ends in a shot, which is what makes the windowed client quit on its own.
status=0
window_client "$client_log" 120 --ticks "$ticks" --shot "$run_dir/frame.png" "$address" || status=$?
[ "$status" -eq 0 ] || { cat "$client_log" >&2; exit "$status"; }
wait "$server_pid"
# The numbers are reported only under a complete stamp.
"$here/scripts/stamp.sh" end "$stamp" $$ draws "$client_log" "$render_path"
cat "$stamp"
grep -E '^(mark |memory |timing |untimed |link: |heard )' "$client_log"
echo "server:"
grep -v '^listening ' "$run_dir/frame-server.log"
