#!/bin/sh
# Times the client's scripted fly-through per stage into a TSV report, in the bench's format.
# `frames.sh [report path]`; the default is under the build dir, named by host and time.
set -eu
. "$(dirname "$0")/env.sh"
report=${1:-$out/reports/frames-$(hostname)-$(date +%Y%m%dT%H%M%S).tsv}
mkdir -p "$(dirname "$report")"
with_display "$client" --frames "$report"
