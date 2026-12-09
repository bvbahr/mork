#!/usr/bin/env bash
# Fetches the third-party sources client/deps.pin names, each at its pinned commit, into the
# third-party store (env.sh's dep_dir), where every checkout on the host shares them. A dependency's
# folder is named by its commit, and by its paths when the pin names some, and appears only once its
# sources are whole, so one that exists is the pin. A line that names paths after its commit gets
# only those: fetched without the other files' contents and checked out sparse, for a repository
# whose tree is mostly what the client never reads.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
# Each dependency is a repository of its own. Run from a git hook, these would inherit the hook's
# GIT_DIR and init, fetch into and check out mork's own repository instead.
# shellcheck disable=SC2046 # the variables' names are words
unset $(git rev-parse --local-env-vars)

made=""
trap '[ -z "$made" ] || rm -rf -- "$made"' EXIT
# An interrupted fetch leaves no half folder in the store: an interrupt exits, which runs the EXIT trap.
trap 'exit 130' INT
trap 'exit 143' TERM
pins=$(grep -v -e '^#' -e '^[[:space:]]*$' "$here/client/deps.pin")
while read -r name url commit _; do
    dir=$(dep_dir "$name")
    paths=$(dep_paths "$name")
    [ ! -d "$dir" ] || continue
    echo "$name: fetching $commit"
    mkdir -p "$(dirname "$dir")"
    made=$(mktemp -d "$dir.XXXXXX")
    git -C "$made" init -q
    if [ -n "$paths" ]; then
        git -C "$made" fetch -q --depth 1 --filter=blob:none "$url" "$commit"
        # Anchored at the top, so that a path names one file, not every file of its name.
        # shellcheck disable=SC2046,SC2086 # the paths are words without spaces
        git -C "$made" sparse-checkout set --no-cone $(printf '/%s ' $paths)
    else
        git -C "$made" fetch -q --depth 1 "$url" "$commit"
    fi
    git -C "$made" checkout -q --detach FETCH_HEAD
    # Only the sources are kept: the folder's name is its pin, and nothing reads its history.
    rm -rf -- "$made/.git"
    store_put "$made" "$dir"
    made=""
done <<EOF
$pins
EOF
