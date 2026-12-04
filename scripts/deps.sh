#!/bin/sh
# Fetches the C dependencies client/deps.pin names, each at its pinned commit, under the build folder.
set -eu
. "$(dirname "$0")/env.sh"
# Run from a git hook, git names the checkout being committed in these, and they would win over
# `-C` below: the dependencies' commands would act on the checkout itself.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE

# Each dependency is a repository of its own. Run from a git hook, these would inherit the hook's
# GIT_DIR and init, fetch into and check out mork's own repository instead.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_PREFIX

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
