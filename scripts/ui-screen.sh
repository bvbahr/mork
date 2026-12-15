#!/usr/bin/env bash
# The standing UI scenario: the windowed client held on the screen of a join the server declines,
# which it shows for the whole run, `ui-screen.sh [frames]`. It reports, under the run's stamp, the
# UI's cost on the main thread and the script's on its own, with the screen up, which the UI's
# budget is judged on (D-CBCY4M2MH23FPM7A). The server's content wants an asset pack the client
# lacks, so the client declines every join at its content stage; the client presses quit once the screen has been up
# for the frames asked. The player is new to the server, so the screen that asks whether to trust
# its key is up as long before it. When it measures, as budget.sh's budget_run_measures says by its
# name, it waits for a quiet host first and is void (exit 3) by the void rule's limits (budget.sh's
# gate, budget_run_wait and budget_run_verdict; D-V5L3RY3OGNJDL3DT), as a frame run is. Like one, it
# needs a real display (display_needed), and is refused when that display's GL is a software renderer
# (the gate's verdict, the harness's: tools/harness/src/verdict.rs).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
frames=${1:-$frames_standing_ticks}
case "$frames" in
    *[!0-9]* | "") echo "ui-screen: '$frames' is not a count of frames" >&2; exit 2 ;;
esac
# Two screens' frames, a refresh each at the slowest screen the scenario expects, 30 Hz, and the
# start's slack.
guard=$((frames_guard_base_seconds + 2 * frames / 30))
server_log=$run_dir/ui-screen-server.log
log=$run_dir/ui-screen-client.log

# Whatever can end the run is settled before its stamp begins, which only its verdict follows.
display_needed ui-screen
assets_needed ui-screen
mkdir -p "$run_dir"
cd "$here"
budget_run_wait ui-screen
stamp=$run_dir/ui-screen.stamp
harness stamp begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"
window_fresh "$log"

# A server or client that does not start is the run's failure, judged after its verdict.
status=0
server_start "$server_log" "$guard" skewed || status=$?
if [ "$status" -eq 0 ]; then
    window_client "$log" "$guard" --ui-clicks trust,quit --ui-hold "$frames" "$address" || status=$?
fi
server_end "$status"

fail() {
    echo "FAIL: $1:" >&2
    cat "$log" >&2
    exit 1
}
reported='memory ui frozen:
timing frame [
timing ui [
timing ui-script ['

# The numbers are reported under the stamp, and the run is judged void before anything fails it, as
# a frame run is (tools/harness/src/run/gate.rs): a measurement that did not hold is void whatever the
# run did.
run_status=$status
[ "$server_status" -eq 0 ] || run_status=$server_status
harness stamp-end "$stamp" $$ "$run_status" "$log" "$render_path" || exit $?
cat "$stamp"
grep -E '^display: ' "$log" || true
grep -F -- "$reported" "$log" || true
budget_run_verdict ui-screen "$stamp" "" "$render_path"

[ "$status" -eq 0 ] || fail "the server or the client failed with status $status"
[ "$server_status" -eq 0 ] || { echo "FAIL: the server ended with status $server_status:" >&2; cat "$server_log" >&2; exit "$server_status"; }
grep -q '^declined: ' "$log" || fail "the join was not declined"
grep -q '^ui: the player quit' "$log" || fail "the client did not quit from the screen"
old_ifs=$IFS
IFS='
'
for wanted in $reported; do
    grep -qF -- "$wanted" "$log" || fail "the client did not report '$wanted'"
done
IFS=$old_ifs
