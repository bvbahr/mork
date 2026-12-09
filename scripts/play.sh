#!/usr/bin/env bash
# Starts a local server and the windowed client against it: `play.sh [shot.png]`.
# With a path the client saves a screenshot of the finished visit there and quits. A shot is a
# drawing measurement of the renderer, so it carries a stamp naming its render path and draws on the
# X display MORK_DISPLAY names; with none it is refused unless MORK_SOFTWARE_RENDER=1 asks for a
# software run, under a virtual X server, which measures nothing of the GPU (display_needed). Without
# a path it opens a window on the current display, in which the player plays until they quit.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
shot=${1:-}
[ -z "$shot" ] || display_needed shot
mkdir -p "$run_dir"
cd "$here"

# The stamp opens before the server starts, so that it covers the whole run.
stamp=$run_dir/play.stamp
[ -z "$shot" ] || "$here/scripts/stamp.sh" begin "$stamp" release $$ "$(client_identity linux)" "$(server_identity linux)"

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
    # The shot is reported under the stamp that names the GPU that drew it.
    "$here/scripts/stamp.sh" end "$stamp" $$ draws "$client_log" "$render_path"
    cat "$stamp"
    echo "shot saved to $shot"
else
    # The player keeps their key and the servers they trusted from one play to the next.
    "$(variant_dir linux)/client-window" --content "$(content_dir base)" --assets "$assets_dir" --player "$run_dir/play-player" "$address"
    wait "$server_pid"
fi
