#!/bin/sh
# Generates the conformance fixtures with skelly-assets' own JavaScript, into $ACTORS_FIXTURES.
# SKELLY_ASSETS is a skelly-assets checkout at the tag the fixtures pin; SKELLY is a skelly checkout whose
# engine cross-checks the reference. Without them, fixtures that already exist are kept.
set -eu
. "$(dirname "$0")/env.sh"
if [ -z "${SKELLY_ASSETS:-}" ] && [ -f "$ACTORS_FIXTURES/manifest.json" ]; then
    echo "fixtures: keeping $ACTORS_FIXTURES (set SKELLY_ASSETS and SKELLY to regenerate)"
    exit 0
fi
node "$here/fixtures/gen.mjs" "$ACTORS_FIXTURES"
