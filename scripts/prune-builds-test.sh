#!/usr/bin/env bash
# Proves that prune-builds.sh judges each output in a throwaway MORK_BUILD by its own record, or
# without one by the checkout its build names: one whose recorded checkout is gone, or whose
# recorded path is under a regular file, is dead, listed and removed, and so is one without a
# record whose build (cargo's dep-info, or a library's metadata) names a gone checkout of its key;
# one without a record whose build names no path of its key, whose record names another folder's
# path, whose recorded path is there but no checkout, is under a fifo, or whose checkout is behind
# a link that leads nowhere,
# a folder that can be neither searched nor listed, one that can be searched but not listed, or one
# that lists it but cannot be searched, is unknown, listed and kept; one whose checkout, recorded or
# named by its build, is there is live and not listed, behind a folder that cannot be listed too;
# and neither a folder not named by
# a checkout key, a symbolic link, nor a dead one a process uses is touched. A dry run removes
# nothing. The runs see an environment that asks ls to quote names. That a checkout records itself
# in its own folder, again when the record names another path, and never in a folder it was
# pointed at. That env.sh refuses a checkout the folder of another one, as MORK_OUT or around
# CARGO_TARGET_DIR, and takes its own and one that is no checkout's. And that mise.toml's MORK_OUT keys this checkout's folder as env.sh's checkout_key
# does.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
prune=$here/scripts/prune-builds.sh
work=$run_dir/prune-builds-test
# The folders the runs below can neither search nor list (locked), can search but not list
# (unlisted), and can list but not search (unsearched); reopen opens them to this user again, as a
# run that was killed may have left them closed.
locked=$work/locked
unlisted=$work/unlisted
unsearched=$work/unsearched
reopen() {
    for closed in "$locked" "$unlisted" "$unsearched"; do
        [ -z "$closed" ] || [ ! -d "$closed" ] || chmod 700 "$closed"
    done
}
reopen
rm -rf "$work"
mkdir -p "$work"

failed=0
fail() { echo "prune-builds-test: $*" >&2; failed=1; }

# The one key rule: mise.toml's is the one env.sh's checkout_key states.
if [ -z "${MORK_OUT:-}" ]; then
    fail "MORK_OUT is not set: run it under mise, whose MORK_OUT it checks"
elif [ "$MORK_OUT" != "$build_root/$(checkout_key "$here")" ]; then
    fail "mise.toml names this checkout's folder $MORK_OUT, env.sh's checkout_key $build_root/$(checkout_key "$here")"
fi

# A checkout records itself in its own folder once that is there, and not in one it was pointed at: a
# copy of env.sh in a made-up checkout, sourced by a script of its own.
recording=$work/recording
mkdir -p "$recording/scripts" "$work/recorded"
cp "$here/scripts/env.sh" "$recording/scripts/env.sh"
# shellcheck disable=SC2016 # the script expands it
printf '#!/usr/bin/env bash\n. "$(dirname "$0")/env.sh"\n' > "$recording/scripts/run.sh"
chmod +x "$recording/scripts/run.sh"
recorded=$work/recorded/$(checkout_key "$recording")
env -u MORK_OUT MORK_BUILD="$work/recorded" "$recording/scripts/run.sh"
[ ! -e "$recorded" ] || fail "a script made its checkout's folder only to record it"
mkdir "$recorded" "$work/recorded/other"
env MORK_OUT="$work/recorded/other" MORK_BUILD="$work/recorded" "$recording/scripts/run.sh"
[ ! -e "$work/recorded/other/checkout" ] || fail "a run recorded its checkout in a folder it was pointed at"
env -u MORK_OUT MORK_BUILD="$work/recorded" "$recording/scripts/run.sh"
[ "$(cat "$recorded/checkout" 2> /dev/null)" = "$recording" ] || fail "a run did not record its checkout in its folder"
# A record naming another path, as in a folder copied whole, is written again.
echo "$work/elsewhere" > "$recorded/checkout"
env -u MORK_OUT MORK_BUILD="$work/recorded" "$recording/scripts/run.sh"
[ "$(cat "$recorded/checkout" 2> /dev/null)" = "$recording" ] || fail "a run left a record naming another checkout"

# A checkout is refused another checkout's folder, and only that: one line, saying whose it is and
# what to do.
: > "$recording/Cargo.toml"
echo 'echo ran' >> "$recording/scripts/run.sh"
other=$work/someone-else
foreign=$work/recorded/$(checkout_key "$other")
mkdir "$foreign"
# given <script> [VAR=value]...: the status and both streams of a run of it with those, and no others.
given() {
    local script=$1
    shift
    status=0
    said=$(env -u MORK_OUT -u CARGO_TARGET_DIR MORK_BUILD="$work/recorded" "$@" "$script" 2>&1) || status=$?
}
# refused_folder <what> <owner> [VAR=value]...
refused_folder() {
    local what=$1 owner=$2
    shift 2
    given "$recording/scripts/run.sh" "$@"
    [[ $status != 0 && $said != *$'\n'* && $said == *"$foreign is another checkout's build folder ($owner)"*"cd $recording && mise x -- "* ]] \
        || fail "$what was not refused in one line ($status): $said"
}
# taken_folder <what> <script> [VAR=value]...
taken_folder() {
    local what=$1
    shift
    given "$@"
    [[ $status == 0 && $said == ran ]] || fail "$what was refused ($status): $said"
}
refused_folder "another's MORK_OUT with no record" "no record names it" MORK_OUT="$foreign"
echo "$other" > "$foreign/checkout"
refused_folder "another's MORK_OUT" "$other" MORK_OUT="$foreign"
refused_folder "another's MORK_OUT with a slash" "$other" MORK_OUT="$foreign/"
refused_folder "a CARGO_TARGET_DIR in another's folder" "$other" CARGO_TARGET_DIR="$foreign/cargo"
refused_folder "another's CARGO_TARGET_DIR beside its own MORK_OUT" "$other" MORK_OUT="$recorded" CARGO_TARGET_DIR="$foreign/cargo"
# The same folders where MORK_BUILD ends in a slash, so mise.toml names them with two, or is a symlink.
refused_folder "another's MORK_OUT under a MORK_BUILD with a slash" "$other" \
    MORK_BUILD="$work/recorded/" MORK_OUT="$work/recorded//${foreign##*/}"
refused_folder "another's CARGO_TARGET_DIR under a MORK_BUILD with a slash" "$other" \
    MORK_BUILD="$work/recorded/" CARGO_TARGET_DIR="$work/recorded//${foreign##*/}/cargo"
ln -s recorded "$work/linked"
refused_folder "another's MORK_OUT under a MORK_BUILD that is a symlink" "$other" \
    MORK_BUILD="$work/linked" MORK_OUT="$foreign"
taken_folder "its own folder under a MORK_BUILD with a slash" "$recording/scripts/run.sh" \
    MORK_BUILD="$work/recorded/" MORK_OUT="$work/recorded//${recorded##*/}"
taken_folder "its own folder" "$recording/scripts/run.sh" MORK_OUT="$recorded" CARGO_TARGET_DIR="$recorded/cargo"
taken_folder "a folder that is no checkout's" "$recording/scripts/run.sh" \
    MORK_OUT="$work/recorded/other" CARGO_TARGET_DIR="$work/recorded/other/cargo"
# As scenarios-daily gives the worktree it deploys from: a folder inside a checkout's own.
taken_folder "a folder inside another's" "$recording/scripts/run.sh" \
    MORK_OUT="$foreign/daily" CARGO_TARGET_DIR="$foreign/daily/cargo"
# Where there is no checkout to compare with: a bundle, which has no workspace, and `bash -c`.
bundle=$work/unpacked
mkdir -p "$bundle/scripts"
cp "$recording/scripts/env.sh" "$recording/scripts/run.sh" "$bundle/scripts/"
taken_folder "a bundle" "$bundle/scripts/run.sh" MORK_OUT="$foreign"
# shellcheck disable=SC2016 # the inner shell expands it
said=$(env -u CARGO_TARGET_DIR MORK_BUILD="$work/recorded" MORK_OUT="$foreign" \
    bash -euc '. "$1/scripts/env.sh"; echo ran' "$recording/scripts/no-file" "$recording" 2>&1) || said="$said (refused)"
[ "$said" = ran ] || fail "env.sh sourced from bash -c was refused: $said"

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
# checkout <path>: a made-up checkout, which has scripts/env.sh.
checkout() { mkdir -p "$1/scripts" && : > "$1/scripts/env.sh"; }

checkout "$work/live"
live=$(output "$work/live" "$work/live")
gone=$(output "$work/gone" "$work/gone")
# A record whose path is under a file: nothing can be at it.
: > "$work/file"
under_file=$(output "$work/file/checkout" "$work/file/checkout")
# A record whose path is under a fifo, which is in the way but no regular file: it proves nothing.
mkfifo "$work/fifo"
under_fifo=$(output "$work/fifo/checkout" "$work/fifo/checkout")
# A record whose path is under a link that leads nowhere, which proves nothing.
ln -s "$work/nowhere" "$work/link"
under_link=$(output "$work/link/checkout" "$work/link/checkout")
unrecorded=$(output "$work/unrecorded")
# Folders cargo made bare, with no record, whose build names their checkout: in its dep-info, or in
# a library's metadata, which is binary. One whose checkout is gone is dead, one whose checkout is
# there is live, and one whose build names only a gone path of another key is unknown.
# built <checkout path> <file in its folder> <path the file names>: such a folder.
built() {
    built_folder=$(output "$1")
    mkdir -p "$(dirname "$built_folder/$2")"
    case $2 in
        *.d) printf '%s: %s %s\n' "$built_folder/$2" "$3/core/src/lib.rs" "$3/core/src/actors/mod.rs" ;;
        *) printf 'rust\0\0\0\4\1%s\0\377\2/+/0\0' "$3" ;;
    esac > "$built_folder/$2"
    echo "$built_folder"
}
built_gone=$(built "$work/built-gone" cargo/debug/deps/core-0123456789abcdef.d "$work/built-gone")
built_meta_gone=$(built "$work/built-meta-gone" cargo/debug/deps/libcore-0123456789abcdef.rmeta \
    "$work/built-meta-gone")
checkout "$work/built-live"
built_live=$(built "$work/built-live" cargo/debug/mork-server.d "$work/built-live")
built_other=$(built "$work/built-other" cargo/debug/deps/core-0123456789abcdef.d "$work/built-elsewhere")
mismatched=$(output "$work/mismatched" "$work/other-gone")
mkdir -p "$work/no-checkout"
no_checkout=$(output "$work/no-checkout" "$work/no-checkout")
# A live checkout behind a folder that the runs below cannot search (mode 000), whose path no
# lookup can find. Where mode 000 does not stop a search (root, or a capability to override it),
# the case cannot be made and is left out.
locked_output=""
checkout "$locked/live"
chmod 000 "$locked"
if [ -e "$locked/live" ]; then
    chmod 700 "$locked"
    rm -rf "$locked"
    locked=""
    echo "prune-builds-test: mode 000 does not stop this user's search: that case is left out"
else
    chmod 700 "$locked"
    locked_output=$(output "$locked/live" "$locked/live")
fi
# A gone checkout behind a folder that the runs below can search but not list (mode 100), which
# no listing proves absent, and a live one beside it, which a lookup still finds. Where mode 100
# does not stop a listing, the case is left out.
unlisted_live=""
unlisted_gone=""
checkout "$unlisted/live"
chmod 100 "$unlisted"
if ls -- "$unlisted/" > /dev/null 2>&1; then
    chmod 700 "$unlisted"
    rm -rf "$unlisted"
    unlisted=""
    echo "prune-builds-test: mode 100 does not stop this user's listing: that case is left out"
else
    chmod 700 "$unlisted"
    unlisted_live=$(output "$unlisted/live" "$unlisted/live")
    unlisted_gone=$(output "$unlisted/gone" "$unlisted/gone")
fi
# A live checkout behind a folder that the runs below can list but not search (mode 400), whose
# name, with a space in it, the listing has while no lookup finds it. Where mode 400 does not stop
# a search, the case is left out.
unsearched_live=""
checkout "$unsearched/live it"
chmod 400 "$unsearched"
if [ -e "$unsearched/live it" ]; then
    chmod 700 "$unsearched"
    rm -rf "$unsearched"
    unsearched=""
    echo "prune-builds-test: mode 400 does not stop this user's search: that case is left out"
else
    chmod 700 "$unsearched"
    unsearched_live=$(output "$unsearched/live it" "$unsearched/live it")
fi
# A dead output that a process still works in. The process says on one FIFO whether it got into its
# folder, then reads another, which the script holds open and never writes, so it stays there until
# the script stops it. The script opens both FIFOs both ways, which waits for no other end, and
# gives up on the answer after a minute, so a process that never starts leaves nothing blocked. The
# process keeps neither of the script's ends, so its read ends with the script, however it ends.
busy=$(output "$work/busy" "$work/busy")
in_busy=$work/in-busy
busy_hold=$work/busy-hold
mkfifo "$in_busy" "$busy_hold"
exec {in_busy_fd}<> "$in_busy" {busy_hold_fd}<> "$busy_hold"
(
    exec {in_busy_fd}>&- {busy_hold_fd}>&-
    cd "$busy/cargo" || { echo out > "$in_busy"; exit 1; }
    echo in > "$in_busy"
    exec cat "$busy_hold"
) &
stop_on_exit $!
# Folders that are not a checkout's: names that are not checkout keys, and a key-named link.
mkdir -p "$build/third-party/deps" "$build/reference" "$build/cargo" "$build/U-HHY4JEQIQJ7DFSUV" \
    "$build/$(checkout_key "$work/gone" | cut -c1-11)" "$work/linked"
ln -s "$work/linked" "$build/$(checkout_key "$work/linked-away")"
# The process must be in its folder before the prune looks.
where=""
read -r -t 60 -u "$in_busy_fd" where || true
[ "$where" = in ] || { echo "prune-builds-test: the busy process did not get into its folder: ${where:-no answer}" >&2; exit 1; }

everything=$(cd "$build" && find . | sort)
keys() { for folder in "$@"; do basename "$folder"; done | sort; }

# The dead folders and the unknown ones, and how many are unknown.
deads=$(keys "$gone" "$under_file" "$built_gone" "$built_meta_gone")
dead_count=$(echo "$deads" | grep -c '')
unknowns=$(keys "$unrecorded" "$built_other" "$mismatched" "$no_checkout" "$under_fifo" "$under_link" \
    ${locked_output:+"$locked_output"} ${unlisted_gone:+"$unlisted_gone"} \
    ${unsearched_live:+"$unsearched_live"})
unknown_count=$(echo "$unknowns" | grep -c '')

# listed <what> <output>: the run must name the dead, the unknown and the busy folder as such, and
# nothing else.
listed() {
    named=$(awk '$1 == "dead" { print $2 }' "$2" | sort)
    [ "$named" = "$deads" ] || { fail "$1 named dead: $named"; cat "$2" >&2; }
    named=$(awk '$1 == "unknown" { print $2 }' "$2" | sort)
    [ "$named" = "$unknowns" ] || { fail "$1 named unknown: $named"; cat "$2" >&2; }
    grep -q "^in use $(basename "$busy"), kept: $work/busy$" "$2" \
        || { fail "$1 did not keep the folder in use"; cat "$2" >&2; }
    grep -q "^dead $(basename "$gone") .* $work/gone$" "$2" \
        || { fail "$1 did not name the dead folder's checkout"; cat "$2" >&2; }
    grep -q "^dead $(basename "$built_gone") .* $work/built-gone$" "$2" \
        || { fail "$1 did not name the checkout the dead folder's build names"; cat "$2" >&2; }
    [ "$(grep -c '' "$2")" -eq $((dead_count + unknown_count + 2)) ] \
        || { fail "$1 printed other lines"; cat "$2" >&2; }
    grep -q "^.*$dead_count dead folders, .*; $unknown_count unknown, .*, kept" "$2" \
        || { fail "$1's summary is wrong"; cat "$2" >&2; }
}

# The runs see the three folders closed, and all are open again however they end, by a signal too:
# a subshell of its own, whose EXIT trap is not the one stop_on_exit owns, and outside an OR list,
# so that set -e holds in it. QUOTING_STYLE would have ls quote the name with a space in it.
set +e
(
    set -e
    trap reopen EXIT
    trap 'exit 129' HUP
    trap 'exit 130' INT
    trap 'exit 143' TERM
    [ -z "$locked" ] || chmod 000 "$locked"
    [ -z "$unlisted" ] || chmod 100 "$unlisted"
    [ -z "$unsearched" ] || chmod 400 "$unsearched"

    status=0
    QUOTING_STYLE=shell-always MORK_BUILD=$build "$prune" > "$work/dry.out" 2>&1 || status=$?
    [ "$status" -eq 0 ] || { fail "a dry run exited $status"; cat "$work/dry.out" >&2; }
    listed "a dry run" "$work/dry.out"
    [ "$(cd "$build" && find . | sort)" = "$everything" ] || fail "a dry run changed MORK_BUILD"

    status=0
    QUOTING_STYLE=shell-always MORK_BUILD=$build "$prune" --remove > "$work/remove.out" 2>&1 \
        || status=$?
    [ "$status" -eq 0 ] || { fail "a removing run exited $status"; cat "$work/remove.out" >&2; }
    listed "a removing run" "$work/remove.out"
    for folder in "$gone" "$under_file" "$built_gone" "$built_meta_gone"; do
        [ ! -e "$folder" ] || fail "a removing run left the dead $folder"
    done
    for folder in "$live" "$unrecorded" "$built_live" "$built_other" "$mismatched" "$no_checkout" "$under_fifo" "$under_link" \
        ${locked_output:+"$locked_output"} ${unlisted_live:+"$unlisted_live"} \
        ${unlisted_gone:+"$unlisted_gone"} ${unsearched_live:+"$unsearched_live"} \
        "$busy/cargo/file" "$build/third-party/deps" \
        "$build/reference" "$build/cargo" "$build/U-HHY4JEQIQJ7DFSUV" \
        "$build/$(checkout_key "$work/gone" | cut -c1-11)" \
        "$build/$(checkout_key "$work/linked-away")" "$work/linked"; do
        [ -e "$folder" ] || fail "a removing run removed $folder"
    done
    exit "$failed"
)
ran=$?
set -e
[ "$ran" -eq 0 ] || failed=1

status=0
MORK_BUILD=$build "$prune" --remove-all > "$work/usage.out" 2>&1 || status=$?
[ "$status" -eq 2 ] || fail "an unknown flag exited $status, not 2"

exit "$failed"
