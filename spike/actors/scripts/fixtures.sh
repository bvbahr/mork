#!/bin/sh
# Builds the mobs with skelly-assets' own tools and generates the conformance fixtures and copies the meshes from that
# build with its JavaScript, into $ACTORS_FIXTURES. SKELLY_ASSETS is a skelly-assets checkout at the release
# fixtures/skelly-assets.pin names; SKELLY is a skelly checkout whose engine cross-checks the reference. Without them,
# a complete set made from the pinned release is kept.
set -eu
. "$(dirname "$0")/env.sh"
# shellcheck disable=SC2046 # the pin's tag and commit, as words
set -- $(grep -v '^#' "$here/fixtures/skelly-assets.pin")
tag=$1 commit=$2
if [ -z "${SKELLY_ASSETS:-}" ]; then
    # The digest gen.mjs writes of the generator's modules: a set from another generator has other cases or fields.
    generator=$(cat "$here"/fixtures/*.mjs | sha256sum | cut -d' ' -f1)
    if grep -qs "\"commit\":\"$commit\"" "$ACTORS_FIXTURES/manifest.json" &&
        grep -qs "\"generator\":\"$generator\"" "$ACTORS_FIXTURES/manifest.json"; then
        echo "fixtures: keeping $ACTORS_FIXTURES, from skelly-assets $tag (set SKELLY_ASSETS and SKELLY to regenerate)"
        exit 0
    fi
    echo "fixtures: $ACTORS_FIXTURES holds no set this generator made from skelly-assets $tag;" \
        "set SKELLY_ASSETS and SKELLY to make one" >&2
    exit 1
fi
node "$here/fixtures/gen.mjs" "$ACTORS_FIXTURES" "$out/skelly-assets-built"
