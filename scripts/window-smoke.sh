#!/bin/sh
# The windowed client's visit on the shipped content without unpacked assets, under a virtual X
# server: `window-smoke.sh`. Content that asks for actors must not make the assets a requirement of
# every client; one that has none leaves the actors out, says so, and visits as before. The camera
# flies content's views once the short session has ended, and each view's shot checks that the
# terrain drawn was culled for that view's camera: culling must not stop with the session.
set -eu
. "$(dirname "$0")/env.sh"
mkdir -p "$run_dir"
cd "$here"

# The software renderer draws the shipped view a few frames a second, and the core takes chunks in
# a bounded batch a frame, so the client visits a small view: the shipped content with only the
# visit's radius made small.
small_view=$(content_variant small-view)
# Shots after the session that each show another camera's view: one may be of where the camera
# stood when the session ended, so the second is the first that shows culling going on.
ended_shots_wanted=2

server_start "$run_dir/window-smoke-server.log" 60
log=$run_dir/window-smoke-client.log
rm -rf -- "$run_dir/window-smoke-views"
views=$run_dir/window-smoke-views
mkdir -p "$views"
status=0
# The later --assets is the one the client takes, over the unpacked packs window_client names.
MORK_DISPLAY="" window_client "$log" 60 --ui-clicks trust --ticks 10 --shot "$run_dir/window-smoke.png" --view-shots "$views" \
    --content "$small_view" --assets "$run_dir/no-assets" "$address" || status=$?
[ "$status" -eq 0 ] || { echo "FAIL: the window client without assets failed:" >&2; cat "$log" >&2; exit 1; }
grep -q '^actors: left out, as there are no unpacked assets' "$log" \
    || { echo "FAIL: the window client did not say it left the actors out:" >&2; cat "$log" >&2; exit 1; }
ended_shots=$(grep -c '^shot: view .*, session ended$' "$log" || true)
[ "$ended_shots" -ge "$ended_shots_wanted" ] \
    || { echo "FAIL: $ended_shots views shot after the session ended, not $ended_shots_wanted:" >&2; cat "$log" >&2; exit 1; }
wait "$server_pid"
echo "ok: window client without assets, its views culled after the session"
