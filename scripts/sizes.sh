#!/usr/bin/env bash
# Records the archives' sizes in the shelf's size trend, one JSON line an archive keyed to its commit,
# so that a growth can be bisected and traced after the fact (D-KYQJMLQT7PWN4AUQ, `harness sizes`):
#   sizes.sh                      the bundle of this checkout's commit: builds or reuses the build,
#                                 packs it (bundle-archive.sh) and records it; the lead runs it on main
#                                 after each merge (AGENTS.md, Drive)
#   sizes.sh bundle <archive>     a bundle archive made earlier, at another commit (a gap filled)
#   sizes.sh results <archive>    a trial's results archive, come back from the machine it ran on
# An archive that is already recorded adds nothing. The store is `sizes/` on the project's dert shelf
# (`dert shelf`) unless MORK_SIZES_STORE names another folder; each line added is committed there and
# pushed (shelf.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/shelf.sh"

usage="usage: sizes.sh [bundle <archive> | results <archive>]"
case $# in
    0) kind=bundle archive="" ;;
    2) kind=$1 archive=$2 ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
case $kind in
    bundle | results) ;;
    *) echo "$usage" >&2; exit 2 ;;
esac

store=${MORK_SIZES_STORE:-}
if [ -z "$store" ]; then
    command -v dert > /dev/null \
        || { echo "sizes: no dert here to name the shelf, and MORK_SIZES_STORE names no store" >&2; exit 1; }
    store=$(cd "$here" && dert shelf)/sizes
fi

# What this leaves unfinished goes, however it ended.
unpacked=""
# shellcheck disable=SC2329 # called by the trap
cleanup() { [ -z "$unpacked" ] || rm -rf -- "$unpacked"; }
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

if [ -z "$archive" ]; then
    # Sizes are a commit's: a checkout with changes is refused before anything is built.
    identity=$(harness stamp identity)
    if [ "$(printf '%s\n' "$identity" | harness stamp part - changes)" != clean ]; then
        echo "sizes: the checkout has uncommitted changes, so its bundle's sizes would be no commit's" >&2
        exit 1
    fi
    "$here/scripts/bundle-archive.sh"
    archive=$out/mork-bundle-$(printf '%s\n' "$identity" | harness stamp part - name).tar.gz
fi
[ -f "$archive" ] || { echo "sizes: $archive is no file" >&2; exit 1; }

mkdir -p "$out"
unpacked=$(mktemp -d "$out/sizes.XXXXXX")
tar -C "$unpacked" -xzf "$archive"
harness sizes record "$kind" "$archive" "$unpacked" "$store"
shelf_keep "$store" sizes.jsonl "sizes: $(basename "$archive")" sizes
