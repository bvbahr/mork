#!/bin/sh
# Type-checks Luau scripts with Luau's own analyzer, built once from the pinned sources:
# `analyze.sh [script...]`, by default the UI and the bench. The scripts carry their own types for the
# view model and the tree, so a script that misreads either fails here, before the client runs it.
set -eu
. "$(dirname "$0")/env.sh"
[ -f "$deps/luau/CLI/src/Analyze.cpp" ] || { echo "analyze: no Luau in $deps; run \`mise run setup\`" >&2; exit 1; }
out=$build_root/luau-analyze
cmake -S "$deps/luau" -B "$out" -DCMAKE_BUILD_TYPE=Release -DLUAU_BUILD_TESTS=OFF > /dev/null
cmake --build "$out" --target Luau.Analyze.CLI -j "$(nproc)" > /dev/null
[ $# -gt 0 ] || set -- "$here"/ui/*.luau "$here"/scripts/bench.luau
exec "$out/luau-analyze" "$@"
