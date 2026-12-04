#!/bin/sh
# Type-checks Luau scripts with Luau's own analyzer, built once from the pinned sources:
# `analyze.sh [script...]`, by default the UI, the bench and the scripts that must be rejected. The
# scripts take their types for the view model, the intents and the tree from one file the host owns
# (ui/types.luau), so a script that misreads any of them fails here, before the client runs it.
set -eu
. "$(dirname "$0")/env.sh"
[ -f "$deps/luau/CLI/src/Analyze.cpp" ] || { echo "analyze: no Luau in $deps; run \`mise run setup\`" >&2; exit 1; }
out=$build_root/luau-analyze
cmake -S "$deps/luau" -B "$out" -DCMAKE_BUILD_TYPE=Release -DLUAU_BUILD_TESTS=OFF > /dev/null
cmake --build "$out" --target Luau.Analyze.CLI -j "$(nproc)" > /dev/null
if [ $# -gt 0 ]; then exec "$out/luau-analyze" "$@"; fi
"$out/luau-analyze" "$here"/ui/*.luau "$here"/scripts/bench.luau
# Each of these must fail, or the types check nothing.
for rejected in "$here"/scripts/analyze_rejects/*.luau; do
    if "$out/luau-analyze" "$rejected" > /dev/null 2>&1; then
        echo "analyze: $rejected checks, and should not" >&2
        exit 1
    fi
done
echo "analyze: ok, and $(ls "$here"/scripts/analyze_rejects/*.luau | wc -l) rejected"
