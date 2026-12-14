#!/usr/bin/env bash
# Static checks and analysis of the client's own C (PILLARS.md, "Static analysis"):
#   rules     banned functions, approved headers, generated header, strict syntax-only compile,
#             clang-tidy without clang-analyzer-*, and the ignored-result negative control
#   analysis  full clang-tidy (.clang-tidy as configured) and gcc -fanalyzer over every TU
# Third-party code (client/vendor, sokol) is not held to this.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

mode=${1:-}
if [ "$#" -ne 1 ] || { [ "$mode" != rules ] && [ "$mode" != analysis ]; }; then
    echo "usage: lint-c.sh <rules|analysis>" >&2
    exit 2
fi

cd "$here/client"

sources=(src/*.c)
failed=0

# Names of a list file without its comments and blank lines.
entries() { grep -v -e '^#' -e '^$' "$1"; }

if [ "$mode" = rules ]; then
    all_files=$(ls src/*.c src/*.h)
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
fi

"$here/scripts/deps.sh"
if [ ! -s "$include_dir/mork_core.h" ]; then
    echo "lint-c: $include_dir/mork_core.h is missing or empty; run scripts/header.sh first" >&2
    exit 1
fi
sokol=$(dep_dir sokol) luau=$(dep_dir luau) dcimgui=$(dep_dir dcimgui) tlsf=$(dep_dir tlsf)
flags=(-std=c23 -DSOKOL_GLCORE -Isrc -isystem "$sokol" -isystem "$sokol/util" -isystem "$luau/VM/include"
       -isystem "$luau/Compiler/include" -isystem "$dcimgui/src" -isystem "$tlsf")
# pipx's clang-tidy is a Python wrapper around the native binary; resolving it once saves starting
# Python for every translation unit, and falls back to PATH when clang-tidy is already native.
clang_tidy=$(command -v clang-tidy)
IFS= read -r -n 2 magic < "$clang_tidy" || true
if [ "$magic" = '#!' ]; then
    IFS= read -r shebang < "$clang_tidy" || true
    python_bin=${shebang#\#!}
    if [ -x "$python_bin" ]; then
        native_tidy=$("$python_bin" -c \
            'import clang_tidy, pathlib; p = pathlib.Path(clang_tidy.__file__).parent / "data/bin/clang-tidy"; print(p if p.is_file() else "")' \
            2> /dev/null || true)
        [ -z "$native_tidy" ] || clang_tidy=$native_tidy
    fi
fi
# Keep gcc's checks on the generated API, but hold only our own sources and headers to clang-tidy.
# Run both tools in one parallel pool, largest translation units first, so the heaviest files
# start together instead of sitting alone at the tail of two separate barriers. Each job holds its
# output and status in a file and reports in order once all finish, as lint-shell.sh does.
jobs=$(nproc)
mapfile -t by_size < <(stat -c '%s %n' "${sources[@]}" | sort -rn | cut -d' ' -f2-)
wait "$!"
[ "${#by_size[@]}" -eq "${#sources[@]}" ]
reports=$(mktemp -d)
remove_on_exit "$reports"
job_index=0
run_slot() {
    local id=$job_index
    job_index=$((job_index + 1))
    while [ "$(jobs -rp | wc -l)" -ge "$jobs" ]; do wait -n || true; done
    {
        "$@" > "$reports/$id.out" 2>&1 \
            && echo 0 > "$reports/$id.status" || echo 1 > "$reports/$id.status"
    } &
}
for source in "${by_size[@]}"; do
    if [ "$mode" = rules ]; then
        # .clang-tidy stays the one list of checks; subtracting clang-analyzer-* keeps the cheap
        # bugprone and cert rules per commit without maintaining a second list.
        run_slot "$clang_tidy" --quiet --checks=-clang-analyzer-* "$source" -- "${flags[@]}" -isystem "$include_dir"
        run_slot gcc "${flags[@]}" -I"$include_dir" -Wall -Wextra -Wpedantic -Werror -fsyntax-only "$source"
    else
        run_slot "$clang_tidy" --quiet "$source" -- "${flags[@]}" -isystem "$include_dir"
        # GCC's analyzer runs after parsing, so compile to nowhere.
        run_slot gcc "${flags[@]}" -I"$include_dir" -Wall -Wextra -Wpedantic -Werror -fanalyzer -c -o /dev/null "$source"
    fi
done
wait
for ((i = 0; i < job_index; i++)); do
    cat "$reports/$i.out"
    [ "$(< "$reports/$i.status")" = 0 ] || failed=1
done
[ "$failed" -eq 0 ] || exit 1

if [ "$mode" = rules ]; then
    # Negative control: a client that ignores an error must not compile, and for that reason, or the
    # attribute checked above in the header protects nothing.
    ignored='#include "mork_core.h"
void f(MorkCore *core) { mork_core_connect(core, "127.0.0.1:1"); }'
    if diagnostics=$(printf '%s\n' "$ignored" | gcc -std=c23 -Wall -Wextra -Werror -I"$include_dir" -x c -c - -o /dev/null 2>&1); then
        echo "lint-c: ignoring a mork_core_connect result compiled; MORK_NODISCARD does not bite" >&2
        exit 1
    fi
    if ! command grep -qF 'ignoring return value' <<< "$diagnostics"; then
        echo "lint-c: the ignored-result snippet failed for another reason:" >&2
        echo "$diagnostics" >&2
        exit 1
    fi
fi
