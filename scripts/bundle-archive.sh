#!/usr/bin/env bash
# The release bundle as one archive, for a machine deploy does not reach (the limits slice's
# DESIGN.md, Packaging): `bundle-archive.sh [--content <set>]` builds, assembles the bundle (bundle.sh)
# and writes $out/mork-bundle-<name>.tar.gz, <name> being the build's stamp name, which unpacks to
# mork-bundle-<name>/; it says the archive's path and size. There:
#   tar -xzf mork-bundle-<name>.tar.gz && cd mork-bundle-<name>
#   MORK_DISPLAY=:0 scripts/bundle-run.sh trial-view
# --content makes the named set (content/sets/<set>.content.ts) the content the bundle's binaries
# read when they are given none, base unless named, and names the archive and its folder
# mork-bundle-<name>-<set>, so that it never replaces the base archive of the build and the size trend
# (sizes.sh), which takes the base bundle's by its name, does not record it. A set the checkout does not
# hold is refused before anything is built. `mise run bundle --content playtest` ships a playtest.
# Building holds this host's measurement lock shared, as every build here does (deploy.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
# An archive is of the shipped tree, whatever the caller selected: the owner and every other machine get the
# default the game ships with, never the view the reference machine measures at (deploy.sh).
select_content_tree
usage="usage: bundle-archive.sh [--content <set>]"
content_set=base
case $# in
    0) ;;
    2) [ "$1" = --content ] || { echo "$usage" >&2; exit 2; }
       content_set=$2 ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
content_source "$content_set" > /dev/null || exit 2
# The set bundle.sh is handed: none for the base set, which it takes without being asked.
chosen=()
[ "$content_set" = base ] || chosen=("$content_set")

# What this leaves unfinished goes, however it ended.
handed=""
bundle=""
named=""
# shellcheck disable=SC2329 # called by the trap
cleanup() {
    [ -z "$handed" ] || rm -f -- "$handed"
    [ -z "$bundle" ] || rm -rf -- "$bundle"
    [ -z "$named" ] || rm -rf -- "$named"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

[ -z "${MORK_MEASURE_LOCK:-}" ] || budget_lock_shared bundle "$MORK_MEASURE_LOCK"
# The bundle is of this build, by the identity the build hands over (build_lock, env.sh).
handed=$(mktemp)
"$here/scripts/build.sh" linux --bundle "$handed"
built=$(cat "$handed")
bundle=$("$here/scripts/bundle.sh" "$built" "${chosen[@]}")
[ -z "${MORK_MEASURE_LOCK:-}" ] || exec 9>&-
name=mork-bundle-$(harness stamp part "$bundle/provenance" name)
[ "$content_set" = base ] || name=$name-$content_set
archive=$out/$name.tar.gz

# The folder takes the archive's name, so that it unpacks to one folder named as the archive is; the
# archive is written whole, then put in place.
named=$out/$name
rm -rf -- "$named"
mv -- "$bundle" "$named"
bundle=""
tar -C "$out" -czf "$archive.part" "$name"
mv -f -- "$archive.part" "$archive"
echo "bundle: $archive ($(du -h "$archive" | cut -f1))"
