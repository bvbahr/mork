#!/bin/sh
# Renders the UI with no player and saves a screenshot: `shot.sh <variant> <out.png> [client
# flags...]`, e.g. `shot.sh normal ui.png --click drop`. It runs headless on a hardware GPU, or,
# with none, under a virtual X server: the one of the batch it runs in, or one of its own. The
# client is exec'd, so whoever starts this holds the client's pid.
set -eu
. "$(dirname "$0")/env.sh"
render_shots "$1" "$0" "$@"
variant=$1 png=$2
shift 2
mkdir -p "$(dirname "$png")"
cd "$here"
export LSAN_OPTIONS="suppressions=$here/lsan.supp:print_suppressions=0"
export TSAN_OPTIONS="suppressions=$here/tsan.supp:print_suppressions=0:halt_on_error=0"
if [ "$SHOT_RENDER" = headless ]; then exec "$(client_of "$variant")" --headless --stats --shot "$png" "$@"; fi
export DISPLAY="$SHOT_DISPLAY"
exec "$(client_of "$variant")" --stats --shot "$png" "$@"
