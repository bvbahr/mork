#!/usr/bin/env bash
# Makes the plants' meshes (tools/plants) and prints their file's path. Every stage and side of every
# broken tree is cut here, which takes seconds, so the file is kept in the third-party store (env.sh's
# third_party) under a key of what makes it: the generator's sources, node's version and this script.
# It is never committed. A folder that exists holds the whole file.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
tools=$here/tools/plants
description=$(cd "$tools" && node --version && cksum -- *.mjs && cksum < "$here/scripts/plants.sh")
dir=$third_party/plants/$(printf '%s\n' "$description" | store_key)

if [ ! -d "$dir" ]; then
    mkdir -p "$third_party/plants"
    made=$(mktemp -d "$dir.XXXXXX")
    trap 'rm -rf -- "$made"' EXIT
    # An interrupted write leaves no half folder in the store: an interrupt exits, which runs the EXIT trap.
    trap 'exit 130' INT
    trap 'exit 143' TERM
    node "$tools/gen.mjs" "$made/plants.bin"
    printf '%s\n' "$description" > "$made/stamp"
    store_put "$made" "$dir"
    trap - EXIT
fi
echo "$dir/plants.bin"
