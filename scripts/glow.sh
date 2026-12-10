#!/usr/bin/env bash
# Carried light evidence (slice/night, task 3), not a measurement: `glow.sh glow|glow-unlit` has a headless
# player join first and stand on doll-grounded's pad by night, the glowstick in its hand or nothing
# (content/sets/glow.jsonnet, glow-unlit.jsonnet), and the windowed client shoot it from a few metres off, into
# <set>-viewpoints in the run folder. bundle-run.sh's runs glow and glow-unlit.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case "${1:-}" in
    glow | glow-unlit) ;;
    *) echo "usage: glow.sh glow|glow-unlit" >&2; exit 2 ;;
esac
frames_watched=1
frames_run "$1" "$1" 300 synced
