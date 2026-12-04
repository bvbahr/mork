#!/bin/sh
# The windowed client's visit on the shipped content without unpacked assets, under a virtual X
# server: `window-smoke.sh`. Content that asks for actors must not make the assets a requirement of
# every client; one that has none leaves the actors out, says so, and visits as before.
set -eu
. "$(dirname "$0")/env.sh"
mkdir -p "$run_dir"
cd "$here"

# The software renderer draws the shipped view a few frames a second, and the core takes chunks in
# a bounded batch a frame, so the client visits a small view: the shipped content with only the
# visit's radius made small.
small_view_radius=2
small_view=$run_dir/small-view-content
rm -rf -- "$small_view"
cp -R content "$small_view"
node -e '
const fs = require("fs");
const [path, radius] = process.argv.slice(1);
const client = JSON.parse(fs.readFileSync(path, "utf8"));
client.visit.chunks.radius = Number(radius);
fs.writeFileSync(path, JSON.stringify(client, null, 2) + "\n");
' "$small_view/client.json" "$small_view_radius"

server_start "$run_dir/window-smoke-server.log" 60
log=$run_dir/window-smoke-client.log
status=0
# The later --assets is the one the client takes, over the unpacked packs window_client names.
MORK_DISPLAY="" window_client "$log" 60 --ticks 10 --shot "$run_dir/window-smoke.png" \
    --content "$small_view" --assets "$run_dir/no-assets" "$address" || status=$?
[ "$status" -eq 0 ] || { echo "FAIL: the window client without assets failed:" >&2; cat "$log" >&2; exit 1; }
grep -q '^actors: left out, as there are no unpacked assets' "$log" \
    || { echo "FAIL: the window client did not say it left the actors out:" >&2; cat "$log" >&2; exit 1; }
wait "$server_pid"
echo "ok: window client without assets"
