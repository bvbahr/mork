#!/usr/bin/env bash
# Close assembly and gait evidence from the existing crowd renderer, not a gameplay or budget
# scenario: its content set (content/sets/doll-close.jsonnet) makes the crowd one actor of the
# player's kind, walking as the crowd drives it.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
frames_run doll-close doll-close 300 synced
