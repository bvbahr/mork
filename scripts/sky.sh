#!/usr/bin/env bash
# Day and night evidence (slice/night, task 1), not a gameplay or budget scenario: `sky.sh day|night`
# shoots the content's standing viewpoints, the open sky and the cave among them, in a world started at
# noon (content/sets/day.jsonnet) or at midnight (content/sets/night.jsonnet), into sky-day-viewpoints
# or sky-night-viewpoints in the run folder; bundle-run.sh's runs sky-day and sky-night.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case "${1:-}" in
    day | night) ;;
    *) echo "usage: sky.sh day|night" >&2; exit 2 ;;
esac
frames_run "sky-$1" "$1" 300 synced
