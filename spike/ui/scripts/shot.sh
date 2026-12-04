#!/bin/sh
# Renders the UI headless under a virtual X server and saves a screenshot:
# `shot.sh <variant> <out.png> [client flags...]`, e.g. `shot.sh normal ui.png --click drop`.
set -eu
variant=$1 png=$2
shift 2
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$(dirname "$png")"
cd "$here"
export LSAN_OPTIONS="suppressions=$here/lsan.supp:print_suppressions=0"
export TSAN_OPTIONS="suppressions=$here/tsan.supp:print_suppressions=0:halt_on_error=0"
exec xvfb-run -a -s "-screen 0 1024x768x24" \
    "/scratch/agent2/mork/build/ui-spike/$variant/ui-spike" --stats --shot "$png" "$@"
