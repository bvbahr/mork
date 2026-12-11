# shellcheck shell=bash disable=SC2154 # the scripts that source this source env.sh first, which sets here
# Sourced by the scripts that keep records in a store on the dert shelf (scenarios-store.sh,
# sizes.sh), after env.sh: the shelf is a git repository kept in sync with its origin, so each change
# to a store is a commit of its own, pushed.

# shelf_keep <store> <path in the store> <message> <who>: commits the store's <path> with the message,
# and pushes it. A change that leaves the path as committed makes no commit, and a push that fails is
# said, as <who>, and left for the next. A store in no repository of its own, which is in none, or is
# in this checkout (a folder under its build folder; another checkout's is not told apart, and no
# default store lies in one), or one git refuses (another user's, unless git is told it is safe), is
# not committed, and that is said.
shelf_keep() {
    local store=$1 path=$2 message=$3 who=$4 top
    if ! top=$(git -C "$store" rev-parse --show-toplevel 2> /dev/null) \
        || [ "$top" = "$(git -C "$here" rev-parse --show-toplevel 2> /dev/null)" ]; then
        echo "$who: $store is in no git repository of its own, so \"$message\" is not committed" >&2
        return 0
    fi
    git -C "$store" add -- "$path"
    ! git -C "$store" diff --cached --quiet -- "$path" || return 0
    git -C "$store" commit -q -m "$message" -- "$path"
    git -C "$store" push -q || echo "$who: the store's commit \"$message\" is not pushed yet" >&2
}
