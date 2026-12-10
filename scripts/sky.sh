#!/usr/bin/env bash
# Day and night evidence (slice/night, task 1), not a gameplay or budget scenario: the content's
# standing viewpoints, the open sky and the cave among them, shot in a world started at noon
# (content/sets/day.jsonnet) and in one started at midnight (content/sets/night.jsonnet), into
# day-viewpoints and night-viewpoints in the run folder.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
frames_run day day 300 synced
frames_run night night 300 synced
