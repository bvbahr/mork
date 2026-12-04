#!/bin/sh
# Fetches every pinned C dependency into the deps dir; one already at its pinned commit is left alone.
set -eu
. "$(dirname "$0")/env.sh"
mkdir -p "$deps"
grep -v '^#' "$here/deps.pin" | while read -r name url commit; do
    [ -n "$name" ] || continue
    dir="$deps/$name"
    if [ -d "$dir/.git" ] && [ "$(git -C "$dir" rev-parse HEAD)" = "$commit" ]; then
        continue
    fi
    echo "$name: fetching $commit"
    mkdir -p "$dir"
    git -C "$dir" init -q
    git -C "$dir" fetch -q --depth 1 "$url" "$commit"
    git -C "$dir" checkout -q --detach FETCH_HEAD
done
