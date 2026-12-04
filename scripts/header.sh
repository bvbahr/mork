#!/bin/sh
# Generates the core's C header from the Rust source into the build folder. It is never committed.
# A failed generation leaves no header behind, so a stale one cannot pass for a fresh one.
set -eu
. "$(dirname "$0")/env.sh"

mkdir -p "$include_dir"
header=$include_dir/mork_core.h
rm -f "$header"
if ! (cd "$here" && cbindgen --config core/cbindgen.toml --crate mork-core --output "$header" 2> "$header.log"); then
    cat "$header.log" >&2
    echo "header: generation failed" >&2
    exit 1
fi
rm -f "$header.log"
[ -s "$header" ] || { echo "header: generation made nothing" >&2; exit 1; }
