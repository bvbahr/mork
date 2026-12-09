#!/bin/sh
# Starts a local server and the windowed client against it: `play.sh [shot.png]`.
# With a path the client saves a screenshot of the finished visit there and quits. A shot is a
# drawing measurement of the renderer, so it carries a stamp naming its render path and draws on the
# X display MORK_DISPLAY names; with none it is refused unless MORK_SOFTWARE_RENDER=1 asks for a
# software run, under a virtual X server, which measures nothing of the GPU (display_needed). The shot
# is bundle-run.sh's run of that name: when it measures, as budget.sh's budget_run_measures says, it
# waits for a quiet host first and is void (exit 3) by the void rule's limits (budget.sh's gate,
# budget_run_wait and budget_run_verdict; B-AHDLGENGYCIIONZC), while a software shot, which measures
# nothing, is not judged. Without a path it opens a window on the current display, in which the
# player plays until they quit.
set -eu
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"
shot=${1:-}
[ -z "$shot" ] || display_needed shot
mkdir -p "$run_dir"
cd "$here"

# The stamp opens before the server starts, so that it covers the whole run.
stamp=$run_dir/play.stamp
if [ -n "$shot" ]; then
    budget_run_wait shot
    "$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"
fi

server_start "$run_dir/play-server.log"

if [ -n "$shot" ]; then
    mkdir -p "$(dirname "$shot")"
    client_log=$run_dir/play-client.log
    status=0
    window_client "$client_log" 60 --ui-clicks trust --shot "$shot" "$address" || status=$?
    cat "$client_log"
    # A failed client exits here, and the trap stops the server it leaves behind.
    [ "$status" -eq 0 ] || exit "$status"
    # The server's CPU time counts in the run's own only once it has ended.
    wait "$server_pid"
    # The shot is reported under the stamp that names the GPU that drew it, which is ended for the
    # verdict whatever the machine did meanwhile: a governor or power line that changed voids a shot
    # that measures, rather than failing it, and fails nothing of one that does not.
    budget_stamp_end "$stamp" $$ 0 "$client_log" "$render_path"
    cat "$stamp"
    echo "shot saved to $shot"
    budget_run_verdict shot "$stamp" "" "$render_path"
else
    # The player keeps their key and the servers they trusted from one play to the next.
    "$(variant_dir linux)/client-window" --content "$(content_dir base)" --assets "$assets_dir" --player "$run_dir/play-player" "$address"
    wait "$server_pid"
fi
