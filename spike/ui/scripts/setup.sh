#!/bin/sh
# Fetches every pinned dependency into the deps dir, then builds Janet's amalgamation.
# A dependency already checked out at its pinned commit is left alone.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
deps=/scratch/agent2/mork/deps
mkdir -p "$deps"

fetch() {
    name=$1 url=$2 commit=$3
    dir="$deps/$name"
    if [ -d "$dir/.git" ] && [ "$(git -C "$dir" rev-parse HEAD)" = "$commit" ]; then
        echo "$name: at $commit"
        return
    fi
    echo "$name: fetching $commit"
    mkdir -p "$dir"
    git -C "$dir" init -q
    git -C "$dir" fetch -q --depth 1 "$url" "$commit"
    git -C "$dir" checkout -q --detach FETCH_HEAD
}

grep -v '^#' "$here/deps.pin" | while read -r name url commit; do
    [ -n "$name" ] && fetch "$name" "$url" "$commit"
done

# Janet's documented build generates the single-file amalgamation and its header.
amalg="$deps/janet-amalg"
if [ ! -f "$amalg/janet.c" ] || [ "$deps/janet/.git/HEAD" -nt "$amalg/janet.c" ]; then
    echo "janet: building the amalgamation"
    make -s -C "$deps/janet" -j"$(nproc)" build/c/janet.c build/janet.h
    mkdir -p "$amalg"
    cp "$deps/janet/build/c/janet.c" "$deps/janet/build/janet.h" "$amalg/"
fi
echo "deps ready in $deps"
