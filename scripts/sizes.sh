#!/usr/bin/env bash
# Records the archives' sizes in the shelf's size trend, one JSON line an archive keyed to its commit,
# so that a growth can be bisected and traced after the fact (D-KYQJMLQT7PWN4AUQ, `harness sizes`):
#   sizes.sh                      the bundle of this checkout's commit: builds or reuses the build,
#                                 packs it (bundle-archive.sh) and records it; the lead runs it on main
#                                 after each merge (AGENTS.md, Drive)
#   sizes.sh bundle <archive>     a bundle archive made earlier, at another commit (a gap filled)
#   sizes.sh results <archive>    a trial's results archive, come back from the machine it ran on
# An archive that is already recorded adds nothing. The store is `sizes/` on the project's dert shelf
# (`dert shelf`) unless MORK_SIZES_STORE names another folder; without either the command fails.
# Each line added is committed and pushed (shelf.sh) with the store's .gitattributes, which has git
# merge two clones' lines by keeping both. The bare form's archive is made to be measured, not kept,
# so it is removed once measured: one a merge would otherwise pile up in main's build folder. An archive
# of that name already there, made by `mise run bundle` at this commit, is the same archive and goes with it.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/shelf.sh"

usage="usage: sizes.sh [bundle <archive> | results <archive>]
Store: sizes/ on the project's dert shelf, or set MORK_SIZES_STORE to an existing directory."
case $# in
    0) kind=bundle archive="" ;;
    2) kind=$1 archive=$2 ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
case $kind in
    bundle | results) ;;
    *) echo "$usage" >&2; exit 2 ;;
esac

store=$(shelf_store sizes MORK_SIZES_STORE)

# What this leaves goes, however it ended (remove_on_exit, env.sh).
trap 'exit 130' INT
trap 'exit 143' TERM

if [ -z "$archive" ]; then
    # Sizes are a commit's: a checkout with changes is refused before anything is built.
    identity=$(harness stamp identity)
    if [ "$(printf '%s\n' "$identity" | harness stamp part - changes)" != clean ]; then
        echo "sizes: the checkout has uncommitted changes, so its bundle's sizes would be no commit's" >&2
        exit 1
    fi
    # Named as bundle-archive.sh names it, after the build's stamp name.
    archive=$out/mork-bundle-$(printf '%s\n' "$identity" | harness stamp part - name).tar.gz
    remove_on_exit "$archive"
    "$here/scripts/bundle-archive.sh"
fi
[ -f "$archive" ] || { echo "sizes: $archive is no file" >&2; exit 1; }

mkdir -p "$out"
unpacked=$(mktemp -d "$out/sizes.XXXXXX")
remove_on_exit "$unpacked"
tar -C "$unpacked" -xzf "$archive"
shelf_prepare "$store" MORK_SIZES_STORE
harness sizes record "$kind" "$archive" "$unpacked" "$store"
merged="sizes.jsonl merge=union"
grep -qxF "$merged" "$store/.gitattributes" 2> /dev/null || echo "$merged" >> "$store/.gitattributes"
shelf_keep "$store" "sizes: $(basename "$archive")" sizes sizes.jsonl .gitattributes
