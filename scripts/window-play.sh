#!/usr/bin/env bash
# The windowed client as a player plays it, under a virtual X server: `window-play.sh`. Given neither
# --shot nor --ticks, as `mise run run` starts it, the visit must stay in the world once it is
# playable and has heard the content's ticks, until the player quits: a visit that left would end
# the session under the player, whose keys would then move no one. It sees from the player's eyes
# once the player is in the world, with no key pressed, not from the content's camera path, which
# scenarios fly (window-smoke.sh). Once the client is playable it is held past the time its ticks
# take, checked, and its window closed, as a player ends a visit that has no quit: the close must
# end the client well and its session clean, by the goodbye the core says as it shuts down. Whether
# a run is for play is whether --ticks was given, not its value: a run given --ticks 0, which leaves
# the count to the content, is a scenario's, and is checked first.
set -euo pipefail
shopt -s inherit_errexit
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

# Two sessions: the scenario given --ticks 0, then the played client.
server_log=$run_dir/window-play-server.log
server_start "$server_log" 150 base 2
log=""
client_pid=""
trap 'kill "$server_pid" 2> /dev/null || true; [ -z "$client_pid" ] || pkill -P "$client_pid" 2> /dev/null || true' EXIT
fail() {
    echo "FAIL: $1:" >&2
    cat "$log" >&2
    exit 1
}
# client_end: ends the client started last, which does not quit by itself, as its player would: by
# closing its window. It must then end well; window_client then stops its virtual X server. The pid
# is the subshell's that runs window_client, which the trap above ends a failed run's client through.
client_end() {
    MORK_DISPLAY="" window_close "$log" || fail "the client's window could not be closed"
    status=0
    wait "$client_pid" || status=$?
    client_pid=""
    [ "$status" -eq 0 ] || fail "the client ended with status $status once its window was closed"
}

# --ticks 0 with viewpoint shots and no --shot: accepted, it hears the content's ticks, leaves, and
# flies the viewpoints without the player's eyes. Given no --shot it stays open after, and is closed.
log=$run_dir/window-play-ticks-0-client.log
viewpoints=$run_dir/window-play-ticks-0-viewpoints
rm -rf -- "$viewpoints"
mkdir -p "$viewpoints"
: > "$log"
window_no_assets=yes MORK_DISPLAY="" window_client "$log" 60 --ui-clicks trust --ticks 0 --viewpoint-shots "$viewpoints" \
    --content "$short_view_distance" "$address" &
client_pid=$!
for _ in $(seq 600); do
    grep -q '^shot: viewpoint .*, session ended$' "$log" && break
    kill -0 "$client_pid" 2> /dev/null || break
    sleep 0.1
done
grep -q '^shot: viewpoint .*, session ended$' "$log" || fail "the client given --ticks 0 shot no viewpoint after its session"
heard=$(sed -n 's/^heard \([0-9]*\) ticks, up to server tick .*/\1/p' "$log")
[ -n "$heard" ] && [ "$heard" -ge "$ticks" ] || fail "the client given --ticks 0 did not hear the content's $ticks ticks"
if grep -q "^camera: the player's eyes" "$log"; then
    fail "the camera of the client given --ticks 0 went to the player's eyes"
fi
if grep -q '^FAIL: ' "$log"; then
    fail "the visit of the client given --ticks 0 failed"
fi
client_end

log=$run_dir/window-play-client.log
: > "$log"
window_no_assets=yes MORK_DISPLAY="" window_client "$log" 60 --ui-clicks trust --content "$short_view_distance" "$address" &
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
client_end
# A run for play writes a profile as it quits, which the harness reads: the client writes it and the
# harness reads it, two files that must agree. The shipped library counts the Rust heap into its rows
# (build.sh's heap-counts): joining allocates, so the whole frames counted allocations.
profile=$(sed -n 's/^profile written: //p' "$log" | tr -d '\r')
[ -n "$profile" ] && [ -f "$profile" ] || fail "the played client wrote no profile as it quit"
profile_read=$run_dir/window-play-profile.txt
harness profile "$profile" > "$profile_read" || fail "the harness could not read the played client's profile $profile"
grep -q '^heap: [1-9][0-9]* allocations' "$profile_read" \
    || fail "no whole frame of the played client's profile $profile counted an allocation"

# Both sessions ended with a goodbye: the scenario's as its visit left, the played one's as its
# window closed. A close that said none would leave the server to count that session lost.
log=$server_log
wait "$server_pid" || fail "the server failed"
grep -q '^sessions: started 2 clean 2 declined 0 lost 0' "$log" || fail "the server did not count both sessions clean"
echo "ok: the window client given --ticks 0 flew the viewpoints; the played one stayed in the world, in the player's eyes, playable after $playable, held $hold_seconds s, and ended clean at its window's close, its profile read by the harness ($profile_read)"
