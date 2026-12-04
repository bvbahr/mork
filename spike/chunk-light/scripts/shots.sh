#!/bin/sh
# Shoots every scene into a folder and checks each scene's light on the way.
# `shots.sh [dir]`; the default is under the build dir.
set -eu
. "$(dirname "$0")/env.sh"
dir=${1:-$out/shots}
mkdir -p "$dir"
with_display "$client" --shots "$dir"
echo "shots: $dir"
