#!/bin/sh
# Prints the toolchain, all pinned in mise.toml, and fetches the pinned C dependencies.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)

command -v cbindgen | grep -q "/mise/" || {
    echo "setup: cbindgen is not the mise one (run through mise)" >&2
    exit 1
}
cbindgen --version
zig version
rustc --version
rustup target list --installed | grep -qx x86_64-pc-windows-gnu || {
    echo "setup: rust target x86_64-pc-windows-gnu missing (mise install)" >&2
    exit 1
}
echo "windows target present"

deps=/scratch/agent2/mork/deps
grep -v '^#' "$here/deps.pin" | while read -r name url commit; do
    [ -n "$name" ] || continue
    dir="$deps/$name"
    if [ -d "$dir/.git" ] && [ "$(git -C "$dir" rev-parse HEAD)" = "$commit" ]; then
        echo "$name: at $commit"
        continue
    fi
    echo "$name: fetching $commit"
    mkdir -p "$dir"
    git -C "$dir" init -q
    git -C "$dir" fetch -q --depth 1 "$url" "$commit"
    git -C "$dir" checkout -q --detach FETCH_HEAD
done
