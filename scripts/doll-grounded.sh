#!/bin/sh
# The doll's size against the world, as play stands it: a headless player joins first and stands where the
# server's movement lands it, on a level pad beside terraces one and two voxels high, and the windowed client
# draws it as another player from the player's eye height a few metres off (content/sets/doll-grounded.jsonnet).
# Evidence, not a measurement.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
frames_server_set=doll-grounded
frames_watched=1
frames_run doll-grounded 300 synced --content "$(content_dir doll-grounded)"
