#!/bin/sh
# The standing UI scenario: the windowed client held on the screen of a join the server declines,
# which it shows for the whole run, `ui-screen.sh [frames]`. It reports, under the run's stamp, the
# UI's cost on the main thread and the script's on its own, with the screen up, which the UI's
# budget is judged on (D-CBCY4M2MH23FPM7A). The server's asset packs differ from the client's, so
# it declines every join (D-4YGMDV6C6WHJW46H); the client presses quit once the screen has been up
# for the frames asked. The player is new to the server, so the screen that asks whether to trust
# its key is up as long before it.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
frames=${1:-$frames_standing_ticks}

if [ -z "${MORK_DISPLAY:-}" ] && [ "${MORK_SOFTWARE_RENDER:-}" != 1 ]; then
    echo "ui-screen measures a drawing client: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run" >&2
    exit 2
fi
[ -f "$assets_dir/.unpacked" ] || { echo "ui-screen: no unpacked assets in $assets_dir" >&2; exit 1; }
mkdir -p "$run_dir"
cd "$here"
frames_wait ui-screen
stamp=$run_dir/ui-screen.stamp
"$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

skewed=$(content_dir skewed)
server_log=$run_dir/ui-screen-server.log
server_log_fresh "$server_log"
# Two screens' frames, a refresh each at the slowest screen the scenario expects, 30 Hz, and the
# start's slack.
guard=$((frames_guard_base_seconds + 2 * frames / 30))
server_key=$(server_data "$server_log")
timeout "$guard" "$(server_binary linux)" --listen 127.0.0.1:0 --sessions 1 --content "$skewed" \
    --data "$server_key" > "$server_log" 2>&1 &
server_pid=$!
trap 'kill "$server_pid" 2> /dev/null || true' EXIT
address=$(server_log_address "$server_log") || { echo "the server did not start:" >&2; cat "$server_log" >&2; exit 1; }

log=$run_dir/ui-screen-client.log
fail() {
    echo "FAIL: $1:" >&2
    cat "$log" >&2
    exit 1
}
status=0
window_client "$log" "$guard" --ui-clicks trust,quit --ui-hold "$frames" "$address" || status=$?
# The server's CPU time counts in the run's own only once it has ended. A client that failed leaves
# it waiting on its session, so it is stopped.
server_status=0
if [ "$status" -eq 0 ]; then
    wait "$server_pid" || server_status=$?
else
    kill "$server_pid" 2> /dev/null || true
    wait "$server_pid" || true
fi
reported='memory ui frozen:
timing frame [
timing ui [
timing ui-script ['

# The numbers are reported under the stamp, and the run is judged void before anything fails it, as
# a frame run is (frames_judge): a measurement that did not hold is void whatever the run did.
run_status=$status
[ "$server_status" -eq 0 ] || run_status=1
budget_stamp_end "$stamp" $$ "$run_status" "$log" "$render_path"
cat "$stamp"
grep -E '^display: ' "$log" || true
grep -F -- "$reported" "$log" || true
frames_verdict ui-screen "$stamp" ""

[ "$status" -eq 0 ] || fail "the client ended with status $status"
[ "$server_status" -eq 0 ] || { echo "FAIL: the server failed:" >&2; cat "$server_log" >&2; exit 1; }
grep -q '^declined: ' "$log" || fail "the server did not decline the join"
grep -q '^ui: the player quit' "$log" || fail "the client did not quit from the screen"
old_ifs=$IFS
IFS='
'
for wanted in $reported; do
    grep -qF -- "$wanted" "$log" || fail "the client did not report '$wanted'"
done
IFS=$old_ifs
