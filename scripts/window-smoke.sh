#!/usr/bin/env bash
# The windowed client's visit on the base set without unpacked assets, under a virtual X
# server: `window-smoke.sh`. Content that asks for actors must not make the assets a requirement of
# every client; one given no --assets, with no default folder, leaves the actors out, says so, and
# visits as before, while one whose --assets names no folder does not start. The camera
# flies content's viewpoints once the short session has ended, and each viewpoint's shot checks
# that the terrain drawn was culled for that viewpoint's camera: culling must not stop with the
# session. A scenario's camera flies them and never sees from the player's eyes, which only a run
# for play does (window-play.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
mkdir -p "$run_dir"
cd "$here"

# The software renderer draws the base set's view distance a few frames a second, and the core takes
# chunks in a bounded batch a frame, so the client visits a short view distance: the base set
# with only the view distance made short.
short_view_distance=$(content_dir short-view-distance)
# Shots after the session that each show another viewpoint: one may be of where the camera
# stood when the session ended, so the second is the first that shows culling going on.
ended_shots_wanted=2

server_start "$run_dir/window-smoke-server.log" 60
log=$run_dir/window-smoke-client.log
rm -rf -- "$run_dir/window-smoke-viewpoints"
viewpoints=$run_dir/window-smoke-viewpoints
mkdir -p "$viewpoints"
# A folder given is held to: one that is not there fails the start, before any connect.
given_log=$run_dir/window-smoke-given-client.log
status=0
MORK_DISPLAY="" window_client "$given_log" 60 --ticks 10 --assets "$run_dir/no-assets" "$address" || status=$?
[ "$status" -ne 0 ] || { echo "FAIL: the window client started with --assets naming no folder:" >&2; cat "$given_log" >&2; exit 1; }
grep -q -- '^--assets .* is no folder of unpacked assets' "$given_log" \
    || { echo "FAIL: the window client did not say its --assets names no folder:" >&2; cat "$given_log" >&2; exit 1; }
# None given: the default folder, in a working directory that holds none.
no_assets=$run_dir/window-smoke-no-assets
rm -rf -- "$no_assets"
mkdir -p "$no_assets"
status=0
(cd "$no_assets" && window_default_assets=yes MORK_DISPLAY="" window_client "$log" 60 --ui-clicks trust --ticks 10 \
    --shot "$run_dir/window-smoke.png" --viewpoint-shots "$viewpoints" --content "$short_view_distance" "$address") || status=$?
[ "$status" -eq 0 ] || { echo "FAIL: the window client without assets failed:" >&2; cat "$log" >&2; exit 1; }
grep -q '^actors: left out, as there are no unpacked assets' "$log" \
    || { echo "FAIL: the window client did not say it left the actors out:" >&2; cat "$log" >&2; exit 1; }
if grep -q "^camera: the player's eyes" "$log"; then
    echo "FAIL: the scenario's camera went to the player's eyes:" >&2; cat "$log" >&2; exit 1
fi
ended_shots=$(grep -c '^shot: viewpoint .*, session ended$' "$log" || true)
[ "$ended_shots" -ge "$ended_shots_wanted" ] \
    || { echo "FAIL: $ended_shots viewpoints shot after the session ended, not $ended_shots_wanted:" >&2; cat "$log" >&2; exit 1; }
wait "$server_pid"
echo "ok: window client without assets, its viewpoints culled after the session"
