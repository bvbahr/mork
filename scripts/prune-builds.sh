#!/bin/sh
# Lists the build outputs of checkouts that are gone, and with --remove removes them (`mise run
# prune-builds`). A folder in MORK_BUILD named by a checkout key (env.sh's checkout_key) is that
# checkout's own; it is dead when no worktree of any clone that builds there is the checkout. A
# worktree git calls prunable, whose folder is gone, is not one.
# The clones read are this checkout's and those of every checkout a folder records (env.sh) that
# is still there, so a clone is known once one of its checkouts has run a script since recording
# began; a dry run names the clones it read. A folder whose record names a worktree by another path
# to the same place (a symbolic link) is that worktree's.
# Never listed nor removed: a folder whose name is not a checkout key (the third-party store, the
# reference fixtures and anything else a caller named), and a folder a running process uses, as its
# working folder, executable, root, an open file or a mapped one.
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
# in_list <word> <list>: whether the newline-separated list holds the line.
in_list() {
    case "$newline$2$newline" in *"$newline$1$newline"*) return 0 ;; *) return 1 ;; esac
}

# The checkouts whose clones are read: this one, and each a checkout's folder records.
checkouts=$here
for record in "$build_root"/*/checkout; do
    [ -f "$record" ] || continue
    is_checkout_key "$(basename "$(dirname "$record")")" || continue
    checkouts="$checkouts$newline$(cat "$record")"
done

# Every live worktree of those clones, by the path git names and by its physical one, and the keys
# of those paths.
clones=""
live=""
live_keys=""
while IFS= read -r checkout; do
    [ -d "$checkout" ] || continue
    clone=$(git -C "$checkout" rev-parse --path-format=absolute --git-common-dir 2> /dev/null) || continue
    ! in_list "$clone" "$clones" || continue
    clones="$clones$newline$clone"
    worktrees=$(git -C "$checkout" worktree list --porcelain | awk '
        /^worktree / { path = substr($0, 10); keep = 1 }
        /^(bare|prunable)/ { keep = 0 }
        /^$/ { if (path != "" && keep) print path; path = "" }
        END { if (path != "" && keep) print path }')
    echo "clone $clone: $(printf '%s\n' "$worktrees" | grep -c .) worktrees"
    while IFS= read -r worktree; do
        [ -n "$worktree" ] || continue
        live="$live$newline$worktree"
        live_keys="$live_keys$newline$(checkout_key "$worktree")"
        physical=$(realpath -q -- "$worktree") || continue
        [ "$physical" = "$worktree" ] || live="$live$newline$physical"
    done << EOF
$worktrees
EOF
done << EOF
$checkouts
EOF

# The folders of MORK_BUILD that running processes use, by name. A process that ends meanwhile, or
# one of another user's, is not read.
used=$( {
    find /proc/[0-9]*/cwd /proc/[0-9]*/exe /proc/[0-9]*/root /proc/[0-9]*/fd -maxdepth 1 -type l -printf '%l\n' \
        2> /dev/null || true
    cat /proc/[0-9]*/maps 2> /dev/null || true
} | awk -v root="$root/" '{ at = index($0, root) } at { rest = substr($0, at + length(root)); sub(/\/.*/, "", rest); print rest }' \
    | sort -u)

dead=0
dead_kib=0
for folder in "$build_root"/*; do
    key=$(basename "$folder")
    is_checkout_key "$key" && [ -d "$folder" ] && [ ! -L "$folder" ] || continue
    recorded=""
    [ ! -f "$folder/checkout" ] || recorded=$(cat "$folder/checkout")
    is_live=no
    ! in_list "$key" "$live_keys" || is_live=yes
    if [ "$is_live" = no ] && [ -n "$recorded" ]; then
        physical=$(realpath -q -- "$recorded") && in_list "$physical" "$live" && is_live=yes
    fi
    [ "$is_live" = no ] || continue
    if in_list "$key" "$used"; then
        echo "in use $key, kept: ${recorded:-no record of its checkout}"
        continue
    fi
    kib=$(du -sk -- "$folder" | cut -f1)
    echo "dead $key $(numfmt --from-unit=1024 --to=iec "$kib") ${recorded:-no record of its checkout}"
    dead=$((dead + 1))
    dead_kib=$((dead_kib + kib))
    [ "$remove" = no ] || rm -rf -- "$folder"
done

total=$(numfmt --from-unit=1024 --to=iec "$dead_kib")
if [ "$remove" = yes ]; then
    echo "removed $dead dead folders, $total"
else
    echo "$dead dead folders, $total; a dry run: mise run prune-builds --remove removes them"
fi
