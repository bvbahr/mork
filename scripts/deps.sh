#!/bin/sh
# Fetches the C dependencies client/deps.pin names, each at its pinned commit, under the build folder.
set -eu
. "$(dirname "$0")/env.sh"

grep -v '^#' "$here/client/deps.pin" | while read -r name url commit; do
    [ -n "$name" ] || continue
    dir="$deps_dir/$name"
    if [ -d "$dir/.git" ] && [ "$(git -C "$dir" rev-parse HEAD)" = "$commit" ]; then
        continue
    fi
    echo "$name: fetching $commit"
    mkdir -p "$dir"
    git -C "$dir" init -q
    git -C "$dir" fetch -q --depth 1 "$url" "$commit"
    git -C "$dir" checkout -q --detach FETCH_HEAD
done
