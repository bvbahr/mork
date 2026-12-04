#!/bin/sh
# The windowed client's UI on a join the server refuses, under a virtual X server: `window-ui.sh`.
# The base UI mod must show the refusal in the words of the client's content and offer retry and
# quit; the client presses them as a player would, through the UI's input. Retry must join again,
# to be refused again, and quit must end the client.
set -eu
. "$(dirname "$0")/env.sh"
mkdir -p "$run_dir"
cd "$here"

# The shipped content with the skewed folder's assets laid over it, for a server whose packs differ.
skewed_content=$run_dir/window-ui-skewed-content
rm -rf -- "$skewed_content"
cp -R content "$skewed_content"
cp scripts/test-content-skewed/assets.json "$skewed_content/"

server_log=$run_dir/window-ui-server.log
server_log_fresh "$server_log"
timeout 60 "$(server_binary linux)" --listen 127.0.0.1:0 --sessions 2 --content "$skewed_content" > "$server_log" 2>&1 &
server_pid=$!
trap 'kill "$server_pid" 2> /dev/null || true' EXIT
address=$(server_log_address "$server_log") || { echo "the server did not start:" >&2; cat "$server_log" >&2; exit 1; }

log=$run_dir/window-ui-client.log
status=0
MORK_DISPLAY="" window_client "$log" 60 --ticks 10 --ui-clicks retry,quit "$address" || status=$?
fail() {
    echo "FAIL: $1:" >&2
    cat "$log" >&2
    exit 1
}
[ "$status" -eq 0 ] || fail "the client ended with status $status"
[ "$(grep -c '^refused: .*content packs differ' "$log")" -eq 2 ] || fail "the client was not refused twice"
grep -q '^ui: clicked retry' "$log" || fail "retry was not clicked"
grep -q '^retrying the join' "$log" || fail "retry did not join again"
grep -q '^ui: the player quit' "$log" || fail "quit did not end the client"
wait "$server_pid" || { echo "FAIL: the server failed:" >&2; cat "$server_log" >&2; exit 1; }
grep -q '^sessions: started 2 clean 0 declined 2 lost 0' "$server_log" \
    || { echo "FAIL: the server did not decline two joins:" >&2; cat "$server_log" >&2; exit 1; }
echo "ok: window UI refused, retried and quit"
