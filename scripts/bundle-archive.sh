#!/usr/bin/env bash
# The release bundle as one archive, for a machine deploy does not reach (the limits slice's
# DESIGN.md, Packaging): `bundle-archive.sh` builds, assembles the bundle (bundle.sh) and writes
# $out/mork-bundle-<name>.tar.gz, <name> being the build's stamp name, which unpacks to
# mork-bundle-<name>/; it says the archive's path and size. There:
#   tar -xzf mork-bundle-<name>.tar.gz && cd mork-bundle-<name>
#   MORK_DISPLAY=:0 scripts/bundle-run.sh trial-view
# Building holds this host's measurement lock shared, as every build here does (deploy.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"
[ $# -eq 0 ] || { echo "usage: bundle-archive.sh" >&2; exit 2; }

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
bundle=$("$here/scripts/bundle.sh" "$built")
[ -z "${MORK_MEASURE_LOCK:-}" ] || exec 9>&-
name=mork-bundle-$(harness stamp part "$bundle/provenance" name)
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
