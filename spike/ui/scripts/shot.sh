#!/bin/sh
# Renders the UI headless under a virtual X server and saves a screenshot:
# `shot.sh <variant> <out.png> [client flags...]`, e.g. `shot.sh normal ui.png --click drop`.
# Under scripts/xvfb.sh it uses that shared server; on its own it starts one.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
if [ -z "${SHOT_DISPLAY:-}" ]; then exec "$here/scripts/xvfb.sh" "$0" "$@"; fi
variant=$1 png=$2
shift 2
mkdir -p "$(dirname "$png")"
cd "$here"
export DISPLAY="$SHOT_DISPLAY"
export LSAN_OPTIONS="suppressions=$here/lsan.supp:print_suppressions=0"
export TSAN_OPTIONS="suppressions=$here/tsan.supp:print_suppressions=0:halt_on_error=0"
exec "/scratch/agent2/mork/build/ui-spike/$variant/ui-spike" --stats --shot "$png" "$@"
