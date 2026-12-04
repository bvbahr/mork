#!/bin/sh
# Renders every scene and fails if any pixel is drawn darker than the sim lights it.
set -eu
. "$(dirname "$0")/env.sh"
with_display "$client" --check
