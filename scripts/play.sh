#!/bin/sh
# Starts a local server and the windowed client against it: `play.sh [shot.png]`.
# With a path the client saves a screenshot of the finished visit there and quits: on the X display
# MORK_DISPLAY names when it is set, else under a virtual X server. Without a path it opens a
# window on the current display.
set -eu
. "$(dirname "$0")/env.sh"
shot=${1:-}
mkdir -p "$run_dir"
cd "$here"

log=$run_dir/play-server.log
"$(server_binary linux)" --listen 127.0.0.1:0 --sessions 1 > "$log" 2>&1 &
server_pid=$!
trap 'kill "$server_pid" 2> /dev/null || true' EXIT
address=""
for _ in $(seq 100); do
    address=$(awk '/^listening /{print $2}' "$log")
    [ -n "$address" ] && break
    sleep 0.1
done
[ -n "$address" ] || { echo "play: the server did not start" >&2; cat "$log" >&2; exit 1; }

client=$(variant_dir linux)/client-window
if [ -n "$shot" ]; then
    mkdir -p "$(dirname "$shot")"
    if [ -n "${MORK_DISPLAY:-}" ]; then
        DISPLAY=$MORK_DISPLAY timeout 60 "$client" --shot "$shot" "$address"
    else
        timeout 60 xvfb-run -a -s "-screen 0 3840x2160x24" "$client" --shot "$shot" "$address"
    fi
    echo "shot saved to $shot"
else
    "$client" "$address"
fi
# A failed client exits above, and the trap stops the server it leaves behind.
wait "$server_pid"
