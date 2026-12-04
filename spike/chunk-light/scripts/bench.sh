#!/bin/sh
# Runs the bench for both chunk edges into one TSV report, then prints them side by side.
# `bench.sh [report path]`; the default is under the build dir, named by host and time.
set -eu
. "$(dirname "$0")/env.sh"
report=${1:-$out/reports/bench-$(hostname)-$(date +%Y%m%dT%H%M%S).tsv}
mkdir -p "$(dirname "$report")"
: > "$report"
"$target_dir/release/chunk-light-bench-16" run "$report"
"$target_dir/release/chunk-light-bench-32" run "$report"
"$target_dir/release/chunk-light-bench-16" compare "$report"
echo "report: $report"
