#!/bin/sh
# The windowed client as a player plays it, under a virtual X server: `window-play.sh`. Given neither
# --shot nor --ticks, as `mise run run` starts it, the visit must stay in the world once it is
# playable and has heard the content's ticks, until the player quits: a visit that left would end
# the session under the player, whose keys would then move no one. It sees from the player's eyes
# once the player is in the world, with no key pressed, not from the content's camera path, which
# scenarios fly (window-smoke.sh). Nobody quits here: once the client is playable it is held past
# the time its ticks take, checked, and ended.
set -eu
. "$(dirname "$0")/env.sh"
mkdir -p "$run_dir"
cd "$here"

# The software renderer draws the base set's view distance a few frames a second, so the client
# plays on the base set with only the view distance made short, as window-smoke's does.
short_view_distance=$(content_dir short-view-distance)
# The ticks a visit listens to before it would leave, and how many the server makes a second.
ticks=$(sed -n 's/^ *"ticks": *\([0-9]*\).*/\1/p' "$short_view_distance/client.json")
tick_hz=$(sed -n 's/^ *"tick_hz": *\([0-9]*\).*/\1/p' "$short_view_distance/server.json")
[ -n "$ticks" ] && [ -n "$tick_hz" ] || { echo "FAIL: no visit ticks or tick rate in $short_view_distance" >&2; exit 1; }
# Held after it is playable: the time those ticks take, and a second for the frames that would leave.
hold_seconds=$(((ticks + tick_hz - 1) / tick_hz + 1))

# A run for play flies no viewpoints, so one asked for their shots is refused at its command line.
refused_log=$run_dir/window-play-refused.log
status=0
"$(variant_dir linux)/client-window" --viewpoint-shots "$run_dir/no-viewpoints" 127.0.0.1:1 > "$refused_log" 2>&1 || status=$?
if [ "$status" -ne 2 ] || ! grep -q '^--viewpoint-shots needs --shot or --ticks' "$refused_log"; then
    echo "FAIL: a run for play asked for viewpoint shots ended with status $status:" >&2
    cat "$refused_log" >&2
    exit 1
fi

server_start "$run_dir/window-play-server.log" 60
log=$run_dir/window-play-client.log
client_pid=""
trap 'kill "$server_pid" 2> /dev/null || true; [ -z "$client_pid" ] || pkill -P "$client_pid" 2> /dev/null || true' EXIT
fail() {
    echo "FAIL: $1:" >&2
    cat "$log" >&2
    exit 1
}
: > "$log"
# The later --assets is the one the client takes, over the unpacked packs window_client names.
MORK_DISPLAY="" window_client "$log" 60 --ui-clicks trust --content "$short_view_distance" \
    --assets "$run_dir/no-assets" "$address" &
client_pid=$!
for _ in $(seq 600); do
    grep -q '^mark connect-to-playable: ' "$log" && break
    kill -0 "$client_pid" 2> /dev/null || break
    sleep 0.1
done
playable=$(sed -n 's/^mark connect-to-playable: //p' "$log")
[ -n "$playable" ] || fail "the played client did not become playable"
sleep "$hold_seconds"
kill -0 "$client_pid" 2> /dev/null || fail "the played client ended by itself"
if grep -q '^heard .* ticks, up to server tick ' "$log"; then
    fail "the played client's visit left the world"
fi
if grep -q '^FAIL: ' "$log"; then
    fail "the played client's visit failed"
fi
grep -q "^camera: the player's eyes" "$log" || fail "the played client's camera did not go to the player's eyes"
# The pid is the subshell's that runs window_client: the signal goes to the timeout running the
# client, which passes it on, and window_client then stops its virtual X server.
pkill -TERM -x -P "$client_pid" timeout
wait "$client_pid" 2> /dev/null || true
client_pid=""
echo "ok: the played window client stayed in the world, in the player's eyes, playable after $playable, held $hold_seconds s"
