#!/usr/bin/env bash
# Static analysis of the client's own C: no banned function, no unapproved system header, and
# every source passes clang-tidy and compiles clean under strict warnings and gcc's static analyzer.
# Third-party code (client/vendor, sokol) is not held to this.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
cd "$here/client"

sources=(src/*.c)
all_files=$(ls src/*.c src/*.h)
failed=0

# Names of a list file without its comments and blank lines.
entries() { grep -v -e '^#' -e '^$' "$1"; }

for name in $(entries banned-functions.txt); do
    # shellcheck disable=SC2086 # all_files is a list of paths without spaces
    if grep -nE "(^|[^A-Za-z0-9_])${name}[[:space:]]*\(" $all_files; then
        echo "lint-c: $name is banned (client/banned-functions.txt)" >&2
        failed=1
    fi
done

# Every angle-bracket include that approved-headers.txt does not list.
approved=$(entries approved-headers.txt)
# shellcheck disable=SC2086
unapproved=$(grep -ho '^#[[:space:]]*include <[^>]*>' $all_files | sed 's/.*<\(.*\)>/\1/' | sort -u \
    | grep -vxF "$approved" || true)
for header in $unapproved; do
    echo "lint-c: <$header> is not approved (client/approved-headers.txt)" >&2
    failed=1
done
[ "$failed" -eq 0 ] || exit 1

"$here/scripts/header.sh"
"$here/scripts/deps.sh"
sokol=$(dep_dir sokol) luau=$(dep_dir luau) dcimgui=$(dep_dir dcimgui) tlsf=$(dep_dir tlsf)
flags=(-std=c23 -DSOKOL_GLCORE -Isrc -isystem "$sokol" -isystem "$sokol/util" -isystem "$luau/VM/include"
       -isystem "$luau/Compiler/include" -isystem "$dcimgui/src" -isystem "$tlsf")
# Keep gcc's checks on the generated API, but hold only our own sources and headers to clang-tidy.
# Analyze independent translation units in parallel, as vendor.sh compiles them. xargs fails
# if any invocation fails. GCC's analyzer runs after parsing, so compile to nowhere.
jobs=$(nproc)
printf '%s\0' "${sources[@]}" | xargs -0 -P "$jobs" -I{} clang-tidy --quiet {} -- "${flags[@]}" -isystem "$include_dir"
printf '%s\0' "${sources[@]}" | xargs -0 -P "$jobs" -n 1 gcc "${flags[@]}" -I"$include_dir" \
    -Wall -Wextra -Wpedantic -Werror -fanalyzer -c -o /dev/null

# Negative control: a client that ignores an error must not compile, and for that reason, or the
# attribute checked above in the header protects nothing.
ignored='#include "mork_core.h"
void f(MorkCore *core) { mork_core_connect(core, "127.0.0.1:1"); }'
if diagnostics=$(printf '%s\n' "$ignored" | gcc -std=c23 -Wall -Wextra -Werror -I"$include_dir" -x c -c - -o /dev/null 2>&1); then
    echo "lint-c: ignoring a mork_core_connect result compiled; MORK_NODISCARD does not bite" >&2
    exit 1
fi
if ! printf '%s\n' "$diagnostics" | grep -q 'ignoring return value'; then
    echo "lint-c: the ignored-result snippet failed for another reason:" >&2
    echo "$diagnostics" >&2
    exit 1
fi
