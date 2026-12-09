#!/bin/sh
# Fetches the third-party sources client/deps.pin names, each at its pinned commit, under the build
# folder. A line that names paths after its commit gets only those: fetched without the other files'
# contents and checked out sparse, for a repository whose tree is mostly what the client never reads.
set -eu
. "$(dirname "$0")/env.sh"
# Each dependency is a repository of its own. Run from a git hook, these would inherit the hook's
# GIT_DIR and init, fetch into and check out mork's own repository instead.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_PREFIX

grep -v '^#' "$here/client/deps.pin" | while read -r name url commit paths; do
    [ -n "$name" ] || continue
    dir="$deps_dir/$name"
    # What the checkout was made from: a change of the paths alone fetches again too.
    pinned="$commit $paths"
    if [ -d "$dir/.git" ] && [ "$(git -C "$dir" rev-parse HEAD)" = "$commit" ] \
        && [ "$(cat "$dir/.git/mork-pin" 2> /dev/null || true)" = "$pinned" ]; then
        continue
    fi
    echo "$name: fetching $commit"
    # Made afresh, so that no sparse setting or object of another pin carries over.
    rm -rf -- "$dir"
    mkdir -p "$dir"
    git -C "$dir" init -q
    if [ -n "$paths" ]; then
        git -C "$dir" fetch -q --depth 1 --filter=blob:none "$url" "$commit"
        # Anchored at the top, so that a path names one file, not every file of its name.
        # shellcheck disable=SC2046,SC2086 # the paths are words without spaces
        git -C "$dir" sparse-checkout set --no-cone $(printf '/%s ' $paths)
    else
        git -C "$dir" fetch -q --depth 1 "$url" "$commit"
    fi
    git -C "$dir" checkout -q --detach FETCH_HEAD
    printf '%s\n' "$pinned" > "$dir/.git/mork-pin"
done
