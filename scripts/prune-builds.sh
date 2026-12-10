#!/usr/bin/env bash
# Lists the build outputs of checkouts that are gone, and with --remove removes them (`mise run
# prune-builds`). A folder in MORK_BUILD named by a checkout key (env.sh's checkout_key) is a
# checkout's own, and names its checkout in its record, `checkout` (env.sh); one that cargo made
# bare, with no record, names it in its build (built_from). Each is judged by the path it names
# alone: the clones that share MORK_BUILD cannot all be known, so no worktree list could prove a
# folder dead.
# - dead: its record, or else its build, names a path whose key is the folder's name, and that
#   path is absent (lookup);
# - unknown: it has no record and its build names no path of its key, its record names a path of
#   another key, something is at the path that is no checkout, or the path cannot be looked up; it
#   is listed with its size and kept, --remove too;
# - live, and not listed: a checkout is at the path it names.
# A path is absent only when it is proved so: the nearest of its ancestors that a lookup finds is a
# regular file, or a folder whose listing can be read and does not name the path's next component.
# Behind a folder that cannot be listed or a link that leads nowhere, under a name a listing has but
# no lookup finds, the path is unknown, not absent, and so is a path that is not absolute. Stated
# limits, as the build host has neither: a checkout on a filesystem that is not mounted still reads
# as gone, as nothing tells it from a removed one; and a listing on a filesystem that folds case or
# normalizes names may spell a name otherwise than the path named, which then reads as absent.
# Never listed nor removed: a folder whose name is not a checkout key (the third-party store, the
# reference fixtures and anything else a caller named) and a symbolic link. A dead folder a running
# process uses, as its working folder, executable, root, an open file or a mapped one, is listed as
# in use and kept.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

die() { echo "prune-builds: $*" >&2; exit 2; }

remove=no
case "${1-}:$#" in
    :0) ;;
    --remove:1) remove=yes ;;
    *) die "usage: prune-builds.sh [--remove]" ;;
esac
[ -d "$build_root" ] || { echo "no $build_root: nothing to prune"; exit 0; }
# Processes name the folders they use by their physical paths.
root=$(cd "$build_root" && pwd -P)

newline='
'
# The folders of MORK_BUILD that running processes use, by name. A process that ends meanwhile, or
# one of another user's, is not read.
used=$( {
    find /proc/[0-9]*/cwd /proc/[0-9]*/exe /proc/[0-9]*/root /proc/[0-9]*/fd -maxdepth 1 -type l -printf '%l\n' \
        2> /dev/null || true
    cat /proc/[0-9]*/maps 2> /dev/null || true
} | awk -v root="$root/" '{ at = index($0, root) } at { rest = substr($0, at + length(root)); sub(/\/.*/, "", rest); print rest }' \
    | sort -u)

# size <folder>: its size in KiB.
size() { du -sk -- "$1" | cut -f1; }
human() { numfmt --from-unit=1024 --to=iec "$1"; }

# lookup <path>: "there" when something is at the path; "absent" when the nearest ancestor that a
# lookup finds is a regular file, or a folder whose listing does not name the next component toward
# the path; "unknown" otherwise: a folder that cannot be listed hides what is in it, a name the
# listing has but no lookup finds is unreadable rather than absent, anything else in the way or a
# link that leads nowhere proves nothing, a path that is not absolute would be judged from the
# working folder, and a lookup that fails proves nothing. The one judgement of a checkout's
# absence, made before the folder is listed and again before it is removed; its callers take
# anything but "there" and "absent" as unknown.
# sh's -e, -L, -d and -f are false on any error, so a name they miss is absent only when the
# listing proves it, whether or not its folder can be searched. The listing is ls's, not a glob's:
# a glob that cannot read its folder matches nothing, just as in an empty folder; ls fails instead.
# ls prints one name to a line, as it is, whatever the environment's quoting; -a lists "." and "..",
# which no listing could prove absent.
lookup() {
    case $1 in
        /*) ;;
        *) echo unknown; return ;;
    esac
    if [ -e "$1" ] || [ -L "$1" ]; then
        echo there
        return
    fi
    lookup_at=$1
    while :; do
        lookup_name=$(basename -- "$lookup_at") || { echo unknown; return; }
        lookup_at=$(dirname -- "$lookup_at") || { echo unknown; return; }
        if [ -d "$lookup_at" ]; then
            if lookup_names=$(ls -a1 --quoting-style=literal --show-control-chars \
                -- "${lookup_at%/}/" 2> /dev/null); then
                case "$newline$lookup_names$newline" in
                    *"$newline$lookup_name$newline"*) echo unknown ;;
                    *) echo absent ;;
                esac
            else
                echo unknown
            fi
            return
        fi
        # A regular file in the way, or a link to one, is proof, and -f says so itself; anything
        # else that is there, or a link that resolves to nothing, proves nothing.
        if [ -f "$lookup_at" ]; then
            echo absent
            return
        fi
        if [ -e "$lookup_at" ] || [ -L "$lookup_at" ]; then
            echo unknown
            return
        fi
    done
}

# built_from <folder> <key>: the checkout a folder with no record was built from, as its build names
# it, or nothing. Such a folder is made by cargo run bare under mise, whose CARGO_TARGET_DIR is in
# it, with no script to write the record. Cargo's dep-info (*.d) names the sources a `cargo build`
# built from, and the metadata of each library it compiled (*.rmeta) the folder rustc compiled the
# workspace in, the checkout. Each path they name and each of its ancestors is a candidate, and the
# one whose key is the folder's name is its checkout, as surely as a record's path is: the key is
# what proves it, so where the candidates come from decides only how many folders are judged, never
# a judgement. Read are the paths spelled with letters, digits and _.@+- alone, with no empty, "."
# or ".." component, under a top-level folder the host has, as the metadata is binary and the rest
# of it noise. A build that compiled no library of the workspace and uplifted no binary (`cargo
# test -p <crate> --lib` of a crate with no workspace dependency) names its checkout only in its
# executables' debug information, which is not read: it stays unknown, as does a checkout whose
# path is spelled otherwise.
built_from() {
    built_paths=$(find "$1" -type f \( -name '*.d' -o -name '*.rmeta' \) -print0 2> /dev/null \
        | LC_ALL=C xargs -0 -r grep -a -o -h '/[A-Za-z0-9_.@+-][A-Za-z0-9_./@+-]*' 2> /dev/null \
        | LC_ALL=C sort -u || true)
    [ -n "$built_paths" ] || return 0
    built_tops=$(cut -d/ -f2 <<< "$built_paths" | LC_ALL=C sort -u | while IFS= read -r top; do
        [ -z "$top" ] || [ ! -d "/$top" ] || printf '%s\n' "$top"
    done)
    built_candidates=$(LC_ALL=C awk -F/ -v tops="$built_tops" '
        BEGIN { n = split(tops, t, "\n"); for (i = 1; i <= n; i++) top[t[i]] = 1 }
        $2 in top {
            p = ""
            for (i = 2; i <= NF; i++) {
                if ($i == "" || $i == "." || $i == "..") break
                p = p "/" $i
                print p
            }
        }' <<< "$built_paths" | LC_ALL=C sort -u)
    built_found=""
    while IFS= read -r candidate; do
        [ -n "$candidate" ] || continue
        # A folder that is there and no checkout, as the cargo home's are, could not make the
        # folder dead or live: it is not keyed, which keying a few thousand would cost seconds.
        ! [ -e "$candidate" ] || [ -f "$candidate/scripts/env.sh" ] || continue
        [ "$(checkout_key "$candidate")" = "$2" ] || continue
        # Two paths of one key, which only a collision of the hash makes, leave it unknown.
        [ -z "$built_found" ] || return 0
        built_found=$candidate
    done <<< "$built_candidates"
    [ -z "$built_found" ] || printf '%s\n' "$built_found"
}

dead=0
dead_kib=0
unknown=0
unknown_kib=0
for folder in "$build_root"/*; do
    key=$(basename "$folder")
    is_checkout_key "$key" && [ -d "$folder" ] && [ ! -L "$folder" ] || continue
    path=""
    [ ! -f "$folder/checkout" ] || IFS= read -r path < "$folder/checkout" || true
    [ -n "$path" ] || path=$(built_from "$folder" "$key")
    why=""
    if [ -z "$path" ]; then
        why="no record of its checkout, and its build names no path of its key"
    elif [ "$(checkout_key "$path")" != "$key" ]; then
        why="its record names $path, whose folder is another"
    else
        case $(lookup "$path") in
            there)
                [ -f "$path/scripts/env.sh" ] && continue
                why="its checkout's path $path is there, but is no checkout"
                ;;
            absent) ;;
            *) why="its checkout's path $path cannot be looked up" ;;
        esac
    fi
    if [ -n "$why" ]; then
        kib=$(size "$folder")
        echo "unknown $key $(human "$kib") $why"
        unknown=$((unknown + 1))
        unknown_kib=$((unknown_kib + kib))
        continue
    fi
    case "$newline$used$newline" in
        *"$newline$key$newline"*) echo "in use $key, kept: $path"; continue ;;
    esac
    kib=$(size "$folder")
    if [ "$remove" = yes ]; then
        # The checkout may have come back, or its path become unknown, while the folder was
        # measured.
        case $(lookup "$path") in
            there) echo "came back $key, kept: $path"; continue ;;
            absent) ;;
            *) echo "cannot look up $key's checkout now, kept: $path"; continue ;;
        esac
        rm -rf -- "$folder"
    fi
    echo "dead $key $(human "$kib") $path"
    dead=$((dead + 1))
    dead_kib=$((dead_kib + kib))
done

summary="$dead dead folders, $(human "$dead_kib"); $unknown unknown, $(human "$unknown_kib"), kept"
if [ "$remove" = yes ]; then
    echo "removed the $summary"
else
    echo "$summary; a dry run: mise run prune-builds --remove removes the dead ones"
fi
