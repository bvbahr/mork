#!/bin/sh
# Proves that prune-builds.sh lists and removes the build outputs of checkouts that are gone, and only
# those, on a throwaway MORK_BUILD beside two made-up clones: a clone is found through any of its
# checkouts' records, an output whose record or key names a live worktree stays, one of a worktree
# removed or whose folder is gone goes, and neither a folder not named by a checkout key nor one a
# process uses is touched. A dry run removes nothing. And that mise.toml's MORK_OUT keys this
# checkout's folder as env.sh's checkout_key does.
set -eu
. "$(dirname "$0")/env.sh"
prune=$here/scripts/prune-builds.sh
work=$run_dir/prune-builds-test
rm -rf "$work"
mkdir -p "$work"
# git names worktrees by their physical paths, which the made-up checkouts' keys are taken from.
work=$(cd "$work" && pwd -P)

failed=0
fail() { echo "prune-builds-test: $*" >&2; failed=1; }

# The one key rule: mise.toml's is the one env.sh's checkout_key states.
if [ -z "${MORK_OUT:-}" ]; then
    fail "MORK_OUT is not set: run it under mise, whose MORK_OUT it checks"
elif [ "$MORK_OUT" != "$MORK_BUILD/$(checkout_key "$here")" ]; then
    fail "mise.toml names this checkout's folder $MORK_OUT, env.sh's checkout_key $MORK_BUILD/$(checkout_key "$here")"
fi

# clone <path>: a repository with one commit.
clone() {
    git init -q "$1"
    git -C "$1" -c user.name=test -c user.email=test@test commit -q --allow-empty -m first
}
# A checkout records itself in its own folder once that is there, and not in one it was pointed at: a
# copy of env.sh in a made-up checkout, sourced by a script of its own.
recording=$work/recording
mkdir -p "$recording/scripts" "$work/recorded"
cp "$here/scripts/env.sh" "$recording/scripts/env.sh"
# shellcheck disable=SC2016 # the script expands it
printf '#!/bin/sh\n. "$(dirname "$0")/env.sh"\n' > "$recording/scripts/run.sh"
chmod +x "$recording/scripts/run.sh"
recorded=$work/recorded/$(checkout_key "$recording")
env -u MORK_OUT MORK_BUILD="$work/recorded" "$recording/scripts/run.sh"
[ ! -e "$recorded" ] || fail "a script made its checkout's folder only to record it"
mkdir "$recorded" "$work/recorded/other"
env MORK_OUT="$work/recorded/other" MORK_BUILD="$work/recorded" "$recording/scripts/run.sh"
[ ! -e "$work/recorded/other/checkout" ] || fail "a run recorded its checkout in a folder it was pointed at"
env -u MORK_OUT MORK_BUILD="$work/recorded" "$recording/scripts/run.sh"
[ "$(cat "$recorded/checkout" 2> /dev/null)" = "$recording" ] || fail "a run did not record its checkout in its folder"

build=$work/build
mkdir -p "$build"
# output <checkout path> [recorded path]: the folder the checkout builds into, with a file in it, and
# the record of its checkout when one is named.
output() {
    output_folder=$build/$(checkout_key "$1")
    mkdir -p "$output_folder/cargo"
    echo built > "$output_folder/cargo/file"
    [ -z "${2-}" ] || printf '%s\n' "$2" > "$output_folder/checkout"
    echo "$output_folder"
}

# Clone a, recorded by its own checkout: a live worktree, one removed, one whose folder was deleted
# (prunable), and one whose folder records it through a symbolic link to where it is.
clone "$work/a"
git -C "$work/a" worktree add -q --detach "$work/a-live"
git -C "$work/a" worktree add -q --detach "$work/a-removed"
git -C "$work/a" worktree remove "$work/a-removed"
git -C "$work/a" worktree add -q --detach "$work/a-deleted"
rm -rf "$work/a-deleted"
git -C "$work/a" worktree add -q --detach "$work/a-linked"
ln -s "$work" "$work/link"
a=$(output "$work/a" "$work/a")
a_live=$(output "$work/a-live")
a_removed=$(output "$work/a-removed" "$work/a-removed")
a_deleted=$(output "$work/a-deleted")
a_linked=$(output "$work/link/a-linked" "$work/link/a-linked")
# Clone b, found only through its worktree's record; its own checkout's output carries none.
clone "$work/b"
git -C "$work/b" worktree add -q --detach "$work/b-live"
b=$(output "$work/b")
b_live=$(output "$work/b-live" "$work/b-live")
# A checkout gone without a record, and one gone that a process still works in.
gone=$(output "$work/gone")
busy=$(output "$work/busy" "$work/busy")
(cd "$busy/cargo" && exec sleep 60) &
stop_on_exit $!
# Folders that are not a checkout's: names that are not checkout keys, and a key-named link.
mkdir -p "$build/third-party/deps" "$build/reference" "$build/cargo" "$build/U-HHY4JEQIQJ7DFSUV" \
    "$build/$(checkout_key "$work/gone" | cut -c1-11)" "$work/elsewhere"
ln -s "$work/elsewhere" "$build/$(checkout_key "$work/linked-away")"
# The process must be in its folder before the prune looks.
for _ in $(seq 50); do
    [ "$(find /proc/[0-9]*/cwd -maxdepth 0 -lname "$busy/cargo" 2> /dev/null | head -n 1)" = "" ] || break
    sleep 0.1
done

everything=$(cd "$build" && find . | sort)
dead=$(printf '%s\n' "$a_removed" "$a_deleted" "$gone" | xargs -n 1 basename | sort)

# listed <what> <output>: the keys the run named dead must be the dead ones, and the busy one in use.
listed() {
    named=$(awk '$1 == "dead" { print $2 }' "$2" | sort)
    [ "$named" = "$dead" ] || { fail "$1 named dead: $(echo "$named" | tr '\n' ' '), not $(echo "$dead" | tr '\n' ' ')"; cat "$2" >&2; }
    grep -q "^in use $(basename "$busy"), kept: $work/busy$" "$2" || { fail "$1 did not keep the folder in use"; cat "$2" >&2; }
    grep -q "^clone $work/a/.git: 3 worktrees$" "$2" || { fail "$1 did not read clone a's live worktrees alone"; cat "$2" >&2; }
    grep -q "^clone $work/b/.git: 2 worktrees$" "$2" || { fail "$1 did not read clone b through its worktree's record"; cat "$2" >&2; }
}

status=0
MORK_BUILD=$build "$prune" > "$work/dry.out" 2>&1 || status=$?
[ "$status" -eq 0 ] || { fail "a dry run exited $status"; cat "$work/dry.out" >&2; }
listed "a dry run" "$work/dry.out"
grep -q "^dead $(basename "$a_removed") .* $work/a-removed$" "$work/dry.out" \
    || { fail "a dry run did not name the checkout a dead folder recorded"; cat "$work/dry.out" >&2; }
[ "$(cd "$build" && find . | sort)" = "$everything" ] || fail "a dry run changed MORK_BUILD"

status=0
MORK_BUILD=$build "$prune" --remove > "$work/remove.out" 2>&1 || status=$?
[ "$status" -eq 0 ] || { fail "a removing run exited $status"; cat "$work/remove.out" >&2; }
listed "a removing run" "$work/remove.out"
for folder in "$a_removed" "$a_deleted" "$gone"; do
    [ ! -e "$folder" ] || fail "a removing run left the dead $folder"
done
for folder in "$a" "$a_live" "$a_linked" "$b" "$b_live" "$busy/cargo/file" "$build/third-party/deps" \
    "$build/reference" "$build/cargo" "$build/U-HHY4JEQIQJ7DFSUV" "$build/$(checkout_key "$work/gone" | cut -c1-11)" \
    "$build/$(checkout_key "$work/linked-away")" "$work/elsewhere"; do
    [ -e "$folder" ] || fail "a removing run removed $folder"
done

status=0
MORK_BUILD=$build "$prune" --remove-all > "$work/usage.out" 2>&1 || status=$?
[ "$status" -eq 2 ] || fail "an unknown flag exited $status, not 2"

exit "$failed"
