#!/bin/sh
# Runs one named measurement or check from inside a bundle: `bundle-run.sh bench|shot|client-test [args]`.
# Its logs and shots land under out/ of the bundle, where deploy.sh collects them.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
MORK_OUT=$here/out
export MORK_OUT

run=${1:?usage: bundle-run.sh bench|shot|client-test [args]}
shift
case "$run" in
    bench) exec "$here/scripts/bench.sh" "$@" ;;
    shot) exec "$here/scripts/play.sh" "$MORK_OUT/shots/visit.png" ;;
    client-test) exec "$here/scripts/client-test.sh" linux ;;
    *) echo "bundle-run: unknown run '$run' (bench|shot|client-test)" >&2; exit 2 ;;
esac
