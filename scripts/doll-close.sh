#!/bin/sh
# Close assembly evidence from the existing crowd renderer, not a gameplay or budget scenario: its
# content set (content/sets/doll-close.jsonnet) makes the crowd one actor of the player's kind.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
frames_run doll-close 300 synced --content "$(content_dir doll-close)"
