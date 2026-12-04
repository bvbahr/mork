#!/bin/sh
# Times the 200-item tree over 1200 frames and 5 seconds at the least, in the script language the
# build is for (MORK_UI_HOST): `bench.sh <out.png> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
png=$1 variant=${2:-normal}
exec "$here/scripts/shot.sh" "$variant" "$png" --script "$here/scripts/bench.$script_ext" --frames 1200 --seconds 5
