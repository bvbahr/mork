#!/bin/sh
# Type-checks the UI mods with Luau's own analyzer, built from the pinned Luau: `ui-analyze.sh
# build` builds it, `ui-analyze.sh` checks. The base mod must check against the types the client
# gives (content/ui/types.luau), and each script under client/tests/ui-rejects must not, or the
# types check nothing (D-XWZZ4ZLC54CTEBWR: scripts are checked against the view model before they
# run). The hostile cases of client/tests/ui are not checked: they stand for scripts that never
# were, which the host must survive.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"

analyzer_dir=$out/luau-analyze
analyzer=$analyzer_dir/luau-analyze

if [ "${1:-}" = build ]; then
    [ -f "$deps_dir/luau/CLI/src/Analyze.cpp" ] || { echo "ui-analyze: no Luau in $deps_dir; run \`mise run setup\`" >&2; exit 1; }
    cmake -S "$deps_dir/luau" -B "$analyzer_dir" -DCMAKE_BUILD_TYPE=Release -DLUAU_BUILD_TESTS=OFF > /dev/null
    cmake --build "$analyzer_dir" --target Luau.Analyze.CLI -j "$(nproc)" > /dev/null
    exit 0
fi

[ -x "$analyzer" ] || { echo "ui-analyze: no analyzer; run \`scripts/ui-analyze.sh build\`" >&2; exit 1; }
"$analyzer" content/ui/*.luau
rejects=0
for rejected in client/tests/ui-rejects/*.luau; do
    if "$analyzer" "$rejected" > /dev/null 2>&1; then
        echo "FAIL: $rejected checks, and should not" >&2
        exit 1
    fi
    rejects=$((rejects + 1))
done
echo "ui-analyze: the mods check, and $rejects scripts are rejected"
