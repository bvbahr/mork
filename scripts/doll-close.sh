#!/bin/sh
# Close assembly evidence from the existing crowd renderer, not a gameplay or budget scenario.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
frames_run doll-close 300 synced --actors 1 --content "$(content_dir doll-close)"
