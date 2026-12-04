#!/bin/sh
# Prints reports side by side, such as this host's frames report and the owner's:
# `compare.sh <report.tsv>...`.
set -eu
. "$(dirname "$0")/env.sh"
"$target_dir/release/chunk-light-bench-16" compare "$@"
