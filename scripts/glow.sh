#!/usr/bin/env bash
# Carried light evidence (slice/night, task 3), not a measurement: `glow.sh <set>` has a headless player join
# first and stand by night with the glowstick in its hand or nothing, on doll-grounded's pad (glow, glow-unlit) or
# in a hollow under rock (glow-cave, glow-cave-unlit), each set of content/sets of that name; and the windowed
# client shoot it from a few metres off, into <set>-viewpoints in the run folder. bundle-run.sh's runs of the
# same names.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case "${1:-}" in
    glow | glow-unlit | glow-cave | glow-cave-unlit) ;;
    *) echo "usage: glow.sh glow|glow-unlit|glow-cave|glow-cave-unlit" >&2; exit 2 ;;
esac
frames_watched=1
# A player stands where it spawns, under the open sky: in the cave sets the watched player walks forward into
# a tunnel until the rock stops it (content/sets/glow-cave.jsonnet).
case "$1" in
    glow-cave | glow-cave-unlit) frames_watched_args=(--hold forward --pace 0.3) ;;
esac
frames_run "$1" "$1" 300 synced
