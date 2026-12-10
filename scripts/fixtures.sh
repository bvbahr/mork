#!/usr/bin/env bash
# Makes the actor conformance fixtures in $MORK_OUT/fixtures (tools/fixtures/gen.mjs says what they
# hold) from the reference tools/fixtures/reference.pin names: `fixtures.sh`. A set this generator
# made from the pinned commits is kept. `fixtures.sh --key` prints only the key a set is kept on, so a
# cache of the set (ci.yml) is keyed on exactly what decides whether it is kept. Either way it makes
# its own inputs, as a build does (D-6APLHSJFZUOZ2F3A): it compiles the content it reads (content.sh)
# first, and making a set unpacks the assets it reads (assets_unpack).
# The reference checkouts are SKELLY_ASSETS and SKELLY when set, which must be at the pin, clean and
# prepared; otherwise the pipeline fetches and prepares its own, once per pinned commit, under
# MORK_BUILD, where every checkout on the host shares them. Every check runs before node does, so an
# unprepared checkout is named with the steps that prepare it, not found deep inside the reference.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
# Each reference is a repository of its own. Run from a git hook, these would inherit the hook's
# GIT_DIR and init, fetch into and check out mork's own repository instead (as in deps.sh).
# shellcheck disable=SC2046 # the variables' names are words
unset $(git rev-parse --local-env-vars)
case "$*" in
    "" | --key) ;;
    *) echo "usage: fixtures.sh [--key]" >&2; exit 2 ;;
esac

pin=$here/tools/fixtures/reference.pin
# pinned <name> <field>: the field (2 the tag, 3 the commit) of the pin's line for that repository.
pinned() { awk -v name="$1" -v field="$2" '!/^#/ && $1 == name { print $field }' "$pin"; }
assets_commit=$(pinned skelly-assets 3)
skelly_commit=$(pinned skelly 3)
[ -n "$assets_commit" ] && [ -n "$skelly_commit" ] || { echo "fixtures: $pin names no skelly-assets or skelly commit" >&2; exit 1; }

fixtures=$out/fixtures
# Its report goes to stderr, since --key's output is the key.
"$here/scripts/content.sh" >&2
MORK_CONTENT=$(content_dir base)
export MORK_CONTENT
# The dolls' cases read the release's files as the asset tool unpacks them (dolls.mjs).
MORK_ASSETS=$assets_dir
export MORK_ASSETS
# What made a set besides the pinned commits: every module of the generator, by name in byte order, then
# the content naming the kinds, the pinned release the dolls come from, the pin itself, whose labels (each
# line's tag) the manifest records beside the commits, and node, whose floating point the expected values
# come from. gen.mjs records them all. The pin is hashed whole, so any edit to it, a comment or a space
# included, remakes the set: on purpose, as a pin edit is rare and a rule that tells which edits count
# would be one more place for the key to miss one.
generator=$(cd "$here" && { find tools/fixtures -maxdepth 1 -name '*.mjs' -print0 | LC_ALL=C sort -z \
    | xargs -0 cat; cat "$MORK_CONTENT/actors.json" assets/skelly-release.json "$pin"; } \
    | sha256sum | cut -d' ' -f1)
node_version=$(node --version)
if [ "${1:-}" = --key ]; then
    printf '%s %s %s %s\n' "$assets_commit" "$skelly_commit" "$generator" "$node_version" | sha256sum | cut -d' ' -f1
    exit 0
fi
manifest=$fixtures/manifest.json
if grep -qs "\"commit\":\"$assets_commit\"" "$manifest" && grep -qs "\"commit\":\"$skelly_commit\"" "$manifest" &&
    grep -qs "\"generator\":\"$generator\"" "$manifest" && grep -qs "\"node\":\"$node_version\"" "$manifest"; then
    echo "fixtures: keeping $fixtures"
    exit 0
fi

die() { echo "fixtures: $*" >&2; exit 1; }
assets_unpack

# fetch <repository> <commit> <dir> <prepare>: a checkout of the commit alone in <dir>, prepared by the
# function <prepare>, which runs inside it. It is made beside <dir> and moved there only once prepared,
# so an interrupted fetch leaves nothing that passes for one.
fetch() {
    [ -d "$3" ] && return 0
    echo "fixtures: fetching $1 at $2 into $3"
    rm -rf "$3.partial"
    git init -q "$3.partial"
    git -C "$3.partial" fetch -q --depth 1 "$1" "$2"
    git -C "$3.partial" -c advice.detachedHead=false checkout -q FETCH_HEAD
    (cd "$3.partial" && "$4")
    mv "$3.partial" "$3"
}

# The steps each checkout needs before it can run, which the checks below name when they are missing.
assets_steps="npm ci --prefix tools --no-audit --no-fund, then node tools/sources.mjs"
skelly_steps="git submodule update --init --depth 1, then npm ci --no-audit --no-fund"
prepare_assets() { npm ci --prefix tools --no-audit --no-fund --loglevel=error && node tools/sources.mjs; }
prepare_skelly() { git submodule update -q --init --depth 1 && npm ci --no-audit --no-fund --loglevel=error; }

reference=$build_root/reference
if [ -z "${SKELLY_ASSETS:-}" ]; then
    SKELLY_ASSETS=$reference/skelly-assets-$assets_commit
    fetch https://github.com/roobie/skelly-assets.git "$assets_commit" "$SKELLY_ASSETS" prepare_assets
fi
if [ -z "${SKELLY:-}" ]; then
    SKELLY=$reference/skelly-$skelly_commit
    fetch https://github.com/roobie/skelly.git "$skelly_commit" "$SKELLY" prepare_skelly
fi
export SKELLY_ASSETS SKELLY

# check <name> <checkout> <commit>: at the pinned commit and without edits, or it would build or
# compose differently from the reference the pin names. Read-only: git would otherwise refresh its index.
check() {
    head=$(git --no-optional-locks -C "$2" rev-parse HEAD 2> /dev/null) || die "$2 is not a $1 checkout"
    [ "$head" = "$3" ] || die "$2 is at $head, not the pinned $3: check out $3"
    [ -z "$(git --no-optional-locks -C "$2" status --porcelain --untracked-files=no)" ] || die "$2 has local changes"
}
check skelly-assets "$SKELLY_ASSETS" "$assets_commit"
check skelly "$SKELLY" "$skelly_commit"
[ -d "$SKELLY_ASSETS/tools/node_modules" ] || die "$SKELLY_ASSETS is not prepared; in it run: $assets_steps"
[ -n "$(ls -A "$SKELLY/packages/skelly-assets" 2> /dev/null)" ] && [ -d "$SKELLY/node_modules" ] \
    || die "$SKELLY is not prepared; in it run: $skelly_steps"

node "$here/tools/fixtures/gen.mjs" "$fixtures" "$out/fixtures-mobs" "$generator"
