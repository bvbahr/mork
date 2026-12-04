#!/bin/sh
# Measures the actors: the windowed client draws a crowd of `crowd.sh [actors] [frames]` humanoids
# against a local server, timing the composer on the CPU and the actors on the GPU, and saves a shot
# of the last frame. It draws on the X display MORK_DISPLAY names when it is set, else under a
# virtual X server, whose software GPU times nothing worth judging. The rows are reported under the
# run's stamp; D-CBCY4M2MH23FPM7A holds the budgets they are judged by.
set -eu
. "$(dirname "$0")/env.sh"
# The horde the actor budget is set for.
actors=${1:-300}
frames=${2:-600}
mkdir -p "$run_dir"
cd "$here"
[ -f "$assets_dir/.unpacked" ] \
    || { echo "crowd: no unpacked assets in $assets_dir; mise run test unpacks them" >&2; exit 1; }

stamp=$run_dir/crowd.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

log=$run_dir/crowd-server.log
timeout 120 "$(server_binary linux)" --listen 127.0.0.1:0 --sessions 1 > "$log" 2>&1 &
server_pid=$!
trap 'kill "$server_pid" 2> /dev/null || true' EXIT
address=""
for _ in $(seq 100); do
    address=$(awk '/^listening /{print $2}' "$log")
    [ -n "$address" ] && break
    sleep 0.1
done
[ -n "$address" ] || { echo "crowd: the server did not start" >&2; cat "$log" >&2; exit 1; }

shot=$out/shots/crowd.png
mkdir -p "$(dirname "$shot")"
client=$(variant_dir linux)/client-window
client_log=$run_dir/crowd-client.log
# Mesa's switch for the wait on the screen's refresh: with it, the frame's graphics calls wait out
# the rest of the refresh, and that wait would read as their cost.
set -- env vblank_mode=0 "$client" --assets "$assets_dir" --crowd "$actors" --crowd-frames "$frames" --shot "$shot" "$address"
status=0
if [ -n "${MORK_DISPLAY:-}" ]; then
    DISPLAY=$MORK_DISPLAY timeout 120 "$@" > "$client_log" 2>&1 || status=$?
else
    timeout 120 xvfb-run -a -s "-screen 0 1920x1080x24" "$@" > "$client_log" 2>&1 || status=$?
fi
[ "$status" -eq 0 ] || { cat "$client_log" >&2; exit "$status"; }
wait "$server_pid"
# The numbers are reported only under a complete stamp, which names the GPU that drew them.
"$here/scripts/stamp.sh" end "$stamp" $$ draws "$client_log"
cat "$stamp"
grep '^gpu ' "$client_log"
sed -n '/^crowd: content block/,$p' "$client_log"
echo "shot saved to $shot"
