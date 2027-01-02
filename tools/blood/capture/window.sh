#!/usr/bin/env bash
# Holds the Blood client's pictures against today's client's for every capture: `window.sh <captures> <output folder>`,
# where <captures> holds the README's four. Drawn in software under a virtual X server, as replay.sh draws.
# What the README's table calls red is tried too, as a comparison that can't fail proves nothing.
set -euo pipefail
shopt -s inherit_errexit
if [ "$#" != 2 ]; then
    echo "usage: window.sh <captures> <output folder>" >&2
    exit 2
fi
captures=$(cd "$1" && pwd)
mkdir -p "$2"
output=$(cd "$2" && pwd)
cd "$(dirname "$0")/../../.."
. tools/blood/env.sh
mise run blood:build client.main

failed=0
# draw <green|red> <capture> [client's options]
draw() {
    local expected=$1 capture=$2 status=0 found
    shift 2
    mkdir -p "$output/$capture"
    local log=$output/$capture/replay$(printf '%s' "$@").log
    env -u DISPLAY timeout 2m xvfb-run -a -s "-screen 0 3840x2160x24 -nolisten tcp" \
        "$blood_out/bin/client" replay "$captures/$capture" "$output/$capture" "$@" >"$log" 2>&1 || status=$?
    # A client that died shows neither line, and so is neither.
    found=neither
    if [ "$status" = 0 ] && grep -qx "the picture is the client's" "$log"; then found=green; fi
    if [ "$status" = 1 ] && grep -qx "RED: the picture is not the client's" "$log"; then found=red; fi
    if [ "$found" = "$expected" ]; then
        echo "ok: $capture $* is $found"
    else
        echo "FAILED: $capture $* is $found, not $expected: see $log"
        failed=1
    fi
    grep -E '^frame [0-9]+:' "$log" || true
}

draw red new-ground --wrong faces
draw red new-ground --wrong fog
draw red glow-slates --without terrain_trim
draw red glow-slates --unlit terrain_trim
draw red glow-slates --wrong carried_count
draw red glow-slates-noon --wrong trim_colours
draw red cracks-look-night --without terrain_plain
draw red cracks-look-night --without terrain_ladders
draw red cracks-look-night --unlit terrain_plain
draw red cracks-look-night --unlit terrain_ladders
# Last, so that the pictures left behind are the right ones.
for capture in new-ground glow-slates glow-slates-noon cracks-look-night; do draw green "$capture"; done
exit "$failed"
