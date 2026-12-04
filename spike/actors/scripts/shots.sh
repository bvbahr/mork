#!/bin/sh
# Renders the shot plan to PNGs: `shots.sh [dir]`, by default under MORK_BUILD.
set -eu
. "$(dirname "$0")/env.sh"
dir=${1:-$out/shots}
mkdir -p "$dir"
"$here/scripts/display.sh" --headless "$client_dir/actors-client" "$ACTORS_FIXTURES/mobs" --shots "$dir"
