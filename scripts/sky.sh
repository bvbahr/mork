#!/usr/bin/env bash
# Day and night evidence (slice/night, task 1), not a gameplay or budget scenario:
# `sky.sh day|night|day-enclosed|night-enclosed` shoots, into sky-<set>-viewpoints in the run folder,
# the viewpoints of that content set: the standing ones, the open sky and the cave among them, in a world
# started at noon (content/sets/day.content.ts) or at midnight (night.content.ts); or a tunnel no light
# reaches, deep in fog, then (day-enclosed.content.ts, night-enclosed.content.ts). bundle-run.sh's runs
# sky-day, sky-night, sky-day-enclosed and sky-night-enclosed. Each is a check run: every shot is judged by
# the never-darker check (frames.sh's frames_check), by day and by night.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case "${1:-}" in
    day | night | day-enclosed | night-enclosed) ;;
    *) echo "usage: sky.sh day|night|day-enclosed|night-enclosed" >&2; exit 2 ;;
esac
frames_check=1
# The open sky lights what its shots show; the tunnel, unlit, shows nothing lit by design.
case "$1" in
    day | night) frames_check_needs=lit ;;
esac
frames_run "sky-$1" "$1" 300 synced
