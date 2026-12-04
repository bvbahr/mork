#!/bin/sh
# Runs the bench for both chunk edges into one TSV report, then prints them side by side.
# `bench.sh [report path]`; the default is under the target dir, named by host and time.
set -eu
. "$(dirname "$0")/env.sh"
report=${1:-$target_dir/bench/chunk-light-$(hostname)-$(date +%Y%m%dT%H%M%S).tsv}
mkdir -p "$(dirname "$report")"
: > "$report"
"$target_dir/release/chunk-light-bench-16" run "$report"
"$target_dir/release/chunk-light-bench-32" run "$report"
"$target_dir/release/chunk-light-bench-16" compare "$report"
echo "report: $report"
