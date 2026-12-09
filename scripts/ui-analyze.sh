#!/usr/bin/env bash
# Type-checks the UI mods with Luau's own analyzer, built from the pinned Luau: `ui-analyze.sh
# build` builds it, `ui-analyze.sh` checks. The base mod must check against the types the client
# gives (content/ui/types.luau), and each script under client/tests/ui-rejects must not, or the
# types check nothing (D-XWZZ4ZLC54CTEBWR: scripts are checked against the view model before they
# run). The hostile cases of client/tests/ui are not checked: they stand for scripts that never
# were, which the host must survive.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
cd "$here"

luau=$(dep_dir luau)
# The analyzer is kept in the third-party store (env.sh), in a folder keyed by all it is built from:
# Luau's sources (env.sh's dep_identity), cmake, the C++ compiler, which cmake is told so that the
# key names the one it uses, the configuration and this script, which lays the folder out.
compiler=$(command -v c++) || { echo "ui-analyze: no c++ to build the analyzer with" >&2; exit 1; }
configuration="-DCMAKE_BUILD_TYPE=Release -DLUAU_BUILD_TESTS=OFF -DCMAKE_CXX_COMPILER=$compiler"
luau_identity=$(dep_identity luau)
cmake_version=$(cmake --version)
compiler_version=$(compiler_identity "$compiler")
recipe=$(cksum < "$0")
description=$(printf '%s\n' "$luau_identity" "$cmake_version" "$compiler_version" "$configuration" "$recipe")
analyzer_dir=$third_party/luau-analyze/$(printf '%s\n' "$description" | store_key)
analyzer=$analyzer_dir/luau-analyze

if [ "${1:-}" = build ]; then
    [ ! -d "$analyzer_dir" ] || exit 0
    [ -f "$luau/CLI/src/Analyze.cpp" ] || { echo "ui-analyze: no Luau in $luau; run scripts/deps.sh" >&2; exit 1; }
    mkdir -p "$(dirname "$analyzer_dir")"
    made=$(mktemp -d "$analyzer_dir.XXXXXX")
    trap 'rm -rf -- "$made"' EXIT
    # An interrupted build leaves no half folder in the store: an interrupt exits, which runs the EXIT trap.
    trap 'exit 130' INT
    trap 'exit 143' TERM
    # shellcheck disable=SC2086 # the configuration is words
    cmake -S "$luau" -B "$made/build" $configuration > /dev/null
    cmake --build "$made/build" --target Luau.Analyze.CLI -j "$(nproc)" > /dev/null
    # Only the binary is kept, not cmake's tree.
    mkdir "$made/analyzer"
    cp "$made/build/luau-analyze" "$made/analyzer/"
    printf '%s\n' "$description" > "$made/analyzer/stamp"
    store_put "$made/analyzer" "$analyzer_dir"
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
