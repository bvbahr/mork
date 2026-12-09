#!/bin/sh
# Lists the build outputs of checkouts that are gone, and with --remove removes them (`mise run
# prune-builds`). A folder in MORK_BUILD named by a checkout key (env.sh's checkout_key) is a
# checkout's own, and names its checkout in its record, `checkout` (env.sh). Each is judged by that
# record alone: the clones that share MORK_BUILD cannot all be known, so no worktree list could prove
# a folder dead.
# - dead: its record names a path whose key is the folder's name, and nothing is at that path;
# - unknown: it has no record, its record names a path of another key, or something is at the path
#   that is no checkout; it is listed with its size and kept, --remove too;
# - live, and not listed: a checkout is at the path its record names.
# A checkout on a filesystem that is not mounted reads as gone; the build host mounts none.
# Never listed nor removed: a folder whose name is not a checkout key (the third-party store, the
# reference fixtures and anything else a caller named), a symbolic link, and a folder a running
# process uses, as its working folder, executable, root, an open file or a mapped one.
set -eu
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

dead=0
dead_kib=0
unknown=0
unknown_kib=0
for folder in "$build_root"/*; do
    key=$(basename "$folder")
    is_checkout_key "$key" && [ -d "$folder" ] && [ ! -L "$folder" ] || continue
    path=""
    [ ! -f "$folder/checkout" ] || IFS= read -r path < "$folder/checkout" || true
    why=""
    if [ -z "$path" ]; then
        why="no record of its checkout"
    elif [ "$(checkout_key "$path")" != "$key" ]; then
        why="its record names $path, whose folder is another"
    elif [ -e "$path" ] || [ -L "$path" ]; then
        [ -f "$path/scripts/env.sh" ] && continue
        why="its checkout's path $path is there, but is no checkout"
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
        # The checkout may have come back while the folder was measured.
        if [ -e "$path" ] || [ -L "$path" ]; then
            echo "came back $key, kept: $path"
            continue
        fi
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
