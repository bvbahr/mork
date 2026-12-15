#!/usr/bin/env bash
# Starts a local server and the windowed client against it: `play.sh [shot.png]`.
# With a path the client saves a screenshot of the finished visit there and quits. A shot is a
# drawing measurement of the renderer, so it carries a stamp naming its render path and draws on the
# X display MORK_DISPLAY names; with none it is refused unless MORK_SOFTWARE_RENDER=1 asks for a
# software run, under a virtual X server, which measures nothing of the GPU (display_needed), and on a
# display whose GL is a software renderer it is refused once its client names it (the gate's
# verdict, the harness's: tools/harness/src/verdict.rs). The shot is bundle-run.sh's run of that
# name: when it measures, as budget.sh's budget_run_measures says, it waits for a quiet host first
# and is void (exit 3) by the void rule's limits (budget.sh's gate, budget_run_wait and
# budget_run_verdict; D-V5L3RY3OGNJDL3DT), while a software shot, which measures nothing, is not
# judged. Without a path it opens a window on the current display, in which the player plays until
# they quit.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"
shot=${1:-}
[ -z "$shot" ] || display_needed shot
mkdir -p "$run_dir"
cd "$here"

if [ -n "$shot" ]; then
    client_log=$run_dir/play-client.log
    # Whatever can end the run is settled before its stamp begins, which only its verdict follows;
    # the stamp opens before the server starts, so that it covers the whole run.
    mkdir -p "$(dirname "$shot")"
    budget_run_wait shot
    stamp=$run_dir/play.stamp
    harness stamp begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"
    window_fresh "$client_log"

    # A server or client that does not start is the run's failure, judged after its verdict.
    status=0
    server_start "$run_dir/play-server.log" || status=$?
    if [ "$status" -eq 0 ]; then
        window_client "$client_log" 60 --ui-clicks trust --shot "$shot" "$address" || status=$?
    fi
    server_end "$status"

    # The shot is reported under the stamp that names the GPU that drew it, which is ended for the
    # verdict whatever the machine did meanwhile, and the shot is judged void before anything fails
    # it, as a frame run is (tools/harness/src/run/gate.rs): a governor or power line that changed, or a
    # loaded host, voids a shot that measures whatever its client did, and fails nothing of one that
    # does not.
    run_status=$status
    [ "$server_status" -eq 0 ] || run_status=$server_status
    harness stamp-end "$stamp" $$ "$run_status" "$client_log" "$render_path" || exit $?
    cat "$client_log" "$stamp"
    budget_run_verdict shot "$stamp" "" "$render_path"
    [ "$status" -eq 0 ] || exit "$status"
    [ "$server_status" -eq 0 ] || { echo "the server ended with status $server_status" >&2; exit "$server_status"; }
    echo "shot saved to $shot"
else
    # Keep both the world and the identity the player trusted from one play to the next.
    server_start "$run_dir/play-server.log" '' base 1 "$run_dir/play-server-data"
    "$(variant_dir linux)/client-window" --content "$(content_dir base)" --assets "$assets_dir" --player "$run_dir/play-player" "$address"
    wait "$server_pid"
fi
