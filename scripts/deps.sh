#!/bin/sh
# Fetches the C dependencies client/deps.pin names, each at its pinned commit, into the third-party
# store (env.sh's dep_dir), where every checkout on the host shares them. A dependency's folder is
# named by its commit and appears only once its sources are whole, so one that exists is the pin.
set -eu
. "$(dirname "$0")/env.sh"
# Each dependency is a repository of its own. Run from a git hook, these would inherit the hook's
# GIT_DIR and init, fetch into and check out mork's own repository instead.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR GIT_OBJECT_DIRECTORY GIT_PREFIX

made=""
trap '[ -z "$made" ] || rm -rf -- "$made"' EXIT
# An interrupted fetch leaves no half folder in the store: dash runs the EXIT trap only on exit.
trap 'exit 130' INT
trap 'exit 143' TERM
pins=$(grep -v -e '^#' -e '^[[:space:]]*$' "$here/client/deps.pin")
while read -r name url commit; do
    dir=$(dep_dir "$name")
    [ ! -d "$dir" ] || continue
    echo "$name: fetching $commit"
    mkdir -p "$(dirname "$dir")"
    made=$(mktemp -d "$dir.XXXXXX")
    git -C "$made" init -q
    git -C "$made" fetch -q --depth 1 "$url" "$commit"
    git -C "$made" checkout -q --detach FETCH_HEAD
    # Only the sources are kept: the folder's name is its commit, and nothing reads its history.
    rm -rf -- "$made/.git"
    store_put "$made" "$dir"
    made=""
done <<EOF
$pins
EOF
