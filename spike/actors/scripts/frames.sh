#!/bin/sh
# Times each stage of the client's frame over a fixed scripted run into a TSV report:
# `frames.sh [report path] [client options...]`; the default report is named by host and time.
# Vsync is off, so the frame interval is the work's, not the display's.
set -eu
. "$(dirname "$0")/env.sh"
report=${1:-$out/frames/frames-$(hostname)-$(date +%Y%m%dT%H%M%S).tsv}
[ $# -gt 0 ] && shift
mkdir -p "$(dirname "$report")"
"$here/scripts/display.sh" --headless "$client_dir/actors-client" "$ACTORS_FIXTURES/mobs" --frames "$report" "$@"
