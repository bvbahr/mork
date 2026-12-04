#!/bin/sh
# Runs the bench into a TSV report: `bench.sh [report path]`; the default is named by host and time.
set -eu
. "$(dirname "$0")/env.sh"
report=${1:-$MORK_BUILD/actors/bench/actors-$(hostname)-$(date +%Y%m%dT%H%M%S).tsv}
mkdir -p "$(dirname "$report")"
"$CARGO_TARGET_DIR/release/actors-bench" "$ACTORS_FIXTURES/mobs" "$report"
echo "report: $report"
