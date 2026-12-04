#!/bin/sh
# Static analysis of the client's own C: no banned function, no unapproved system header, and
# every source compiles clean under strict warnings and gcc's static analyzer.
# Third-party code (client/vendor, sokol) is not held to this.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here/client"

sources=$(ls src/*.c)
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
sokol=$deps_dir/sokol
for source in $sources; do
    # The analyzer runs after parsing, so this compiles, to nowhere; sokol's headers are system headers.
    gcc -std=c17 -Wall -Wextra -Wpedantic -Werror -fanalyzer -DSOKOL_GLCORE \
        -I"$include_dir" -Isrc -isystem "$sokol" -isystem "$sokol/util" -c "$source" -o /dev/null
done

# Negative control: a client that ignores a refusal must not compile, or the attribute checked
# above in the header protects nothing.
if printf '#include "mork_core.h"\nvoid f(struct MorkCore *core) { mork_core_connect(core, "127.0.0.1:1"); }\n' \
    | gcc -std=c17 -Wall -Wextra -Werror -I"$include_dir" -x c -c - -o /dev/null 2> /dev/null; then
    echo "lint-c: ignoring a mork_core_connect result compiled; MORK_NODISCARD does not bite" >&2
    exit 1
fi
