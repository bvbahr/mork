# shellcheck shell=bash disable=SC2154 # the scripts that source this source env.sh first, which sets here
# Sourced by the scripts that keep records in a store on the dert shelf (scenarios-store.sh,
# sizes.sh), after env.sh: the shelf is a git repository kept in sync with its origin, so each change
# to a store is a commit of its own, pushed.

# shelf_store <folder> <override variable>: resolve the shelf from this checkout, not the caller's
# directory. Never append a folder to an empty answer: that would name a store under /.
shelf_store() {
    local folder=$1 variable=$2 shelf
    if [[ -v $variable ]]; then
        if [ -z "${!variable}" ]; then
            echo "$folder: $variable is empty" >&2
            return 1
        fi
        if [ ! -d "${!variable}" ]; then
            echo "$folder: $variable is not an existing directory: ${!variable}" >&2
            return 1
        fi
        printf '%s\n' "${!variable}"
    elif shelf=$(cd "$here" && dert shelf) && [ -d "$shelf" ]; then
        printf '%s/%s\n' "$shelf" "$folder"
    else
        echo "$folder: dert shelf did not name a shelf and $variable names no store" >&2
        return 1
    fi
}

# shelf_prepare <store> <override variable>: only a first write on the shared shelf makes a
# store. Never recreate an override, even if it disappeared since lookup.
shelf_prepare() {
    if [[ ! -v $2 && ! -d $1 ]]; then
        mkdir -- "$1"
        chmod g+w -- "$1"
    fi
}

# shelf_keep <store> <message> <who> <path in the store>...: commits the store's paths with the
# message, and pushes it. A change that leaves the paths as committed makes no commit, and a push that
# fails is said, as <who>, and left for the next. A store in no repository of its own, which is in
# none, or is in this checkout's (a folder under a build folder), is not committed, and that is said; a
# repository git refuses (another user's, unless git is told it is safe) fails with git's words, as
# what it holds would be left behind the shelf unsaid.
shelf_keep() {
    local store=$1 message=$2 who=$3 repository
    shift 3
    if ! repository=$(LC_ALL=C git -C "$store" rev-parse --path-format=absolute --git-common-dir 2>&1); then
        case $repository in
            *"not a git repository (or any "*) repository="" ;;
            *) echo "$who: $store's repository is refused, so \"$message\" is not committed: $repository" >&2; return 1 ;;
        esac
    fi
    if [ -z "$repository" ] || [ "$repository" = "$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)" ]; then
        echo "$who: $store is in no git repository of its own, so \"$message\" is not committed" >&2
        return 0
    fi
    git -C "$store" add -- "$@"
    ! git -C "$store" diff --cached --quiet -- "$@" || return 0
    git -C "$store" commit -q -m "$message" -- "$@"
    git -C "$store" push -q || echo "$who: the store's commit \"$message\" is not pushed yet" >&2
}
