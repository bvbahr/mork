# shellcheck shell=bash
# Sourced by the scripts that keep records in a store on the dert shelf (scenarios-store.sh,
# sizes.sh): the shelf is a git repository kept in sync with its origin, so each change to a store is
# a commit of its own, pushed.

# shelf_keep <store> <path in the store> <message> <who>: commits the store's <path> with the message,
# and pushes it, when the store is in a git repository; a change that leaves the path as committed
# makes no commit, and a push that fails is said, as <who>, and left for the next.
shelf_keep() {
    local store=$1 path=$2 message=$3 who=$4
    git -C "$store" rev-parse --is-inside-work-tree > /dev/null 2>&1 || return 0
    git -C "$store" add -- "$path"
    ! git -C "$store" diff --cached --quiet -- "$path" || return 0
    git -C "$store" commit -q -m "$message" -- "$path"
    git -C "$store" push -q || echo "$who: the store's commit \"$message\" is not pushed yet" >&2
}
