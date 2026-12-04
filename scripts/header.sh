#!/bin/sh
# Generates the core's C header from the Rust source into the build folder. It is never committed.
set -eu
. "$(dirname "$0")/env.sh"

mkdir -p "$include_dir"
(cd "$here" && cbindgen --config core/cbindgen.toml --crate mork-core \
    --output "$include_dir/mork_core.h" 2>&1 | grep -v '^WARN' || true)
[ -s "$include_dir/mork_core.h" ] || { echo "header: generation failed" >&2; exit 1; }
