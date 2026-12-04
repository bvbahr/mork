#!/bin/sh
# Fetches every pinned dependency into the deps dir, then builds Janet's amalgamation.
# A dependency already checked out at its pinned commit is left alone.
set -eu
. "$(dirname "$0")/env.sh"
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

if [ "$(cat "$egl_include/commit" 2>/dev/null || true)" != "$egl_registry_commit" ]; then
    for header in EGL/egl.h EGL/eglext.h EGL/eglplatform.h KHR/khrplatform.h; do
        mkdir -p "$egl_include/$(dirname "$header")"
        curl -fsSL -o "$egl_include/$header" "$egl_registry_url/$egl_registry_commit/api/$header"
    done
    echo "$egl_registry_commit" > "$egl_include/commit"
fi
echo "egl headers: at $egl_registry_commit"

# Janet's documented build generates the single-file amalgamation and its header. The removal
# flags must be in its conf before generation, since the boot image references the C functions,
# so it builds from a copy of the pinned tree with the spike's conf in place of upstream's.
amalg="$deps/janet-amalg"
conf="$here/janet/janetconf.h"
stamp="$(git -C "$deps/janet" rev-parse HEAD) $(sha256sum "$conf" | cut -d' ' -f1)"
if [ "$(cat "$amalg/stamp" 2>/dev/null)" != "$stamp" ]; then
    echo "janet: building the amalgamation"
    rm -rf "$deps/janet-mork"
    mkdir -p "$deps/janet-mork" "$amalg"
    git -C "$deps/janet" archive HEAD | tar -x -C "$deps/janet-mork"
    cp "$conf" "$deps/janet-mork/src/conf/janetconf.h"
    make -s -C "$deps/janet-mork" -j"$(nproc)" build/c/janet.c build/janet.h
    cp "$deps/janet-mork/build/c/janet.c" "$deps/janet-mork/build/janet.h" "$amalg/"
    echo "$stamp" > "$amalg/stamp"
fi
echo "deps ready in $deps"
