#!/bin/sh
# Prints the toolchain mise pins and fetches the pinned sokol into the build dir.
set -eu
. "$(dirname "$0")/env.sh"
zig version
rustc --version
cbindgen --version
if [ "$(git -C "$sokol" rev-parse HEAD 2>/dev/null || true)" != "$sokol_commit" ]; then
    mkdir -p "$sokol"
    git -C "$sokol" init -q
    git -C "$sokol" fetch -q --depth 1 "$sokol_url" "$sokol_commit"
    git -C "$sokol" checkout -q --detach FETCH_HEAD
fi
echo "sokol $sokol_commit"
