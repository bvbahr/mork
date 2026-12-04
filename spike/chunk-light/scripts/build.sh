#!/bin/sh
# Builds the bench for both chunk edges. Both builds share one target dir but write the binary to
# the same path, so each is copied out under its edge's name.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"
cargo build --release -p chunk-light-bench
cp "$target_dir/release/chunk-light-bench" "$target_dir/release/chunk-light-bench-16"
cargo build --release -p chunk-light-bench --features edge32
cp "$target_dir/release/chunk-light-bench" "$target_dir/release/chunk-light-bench-32"
