#!/bin/sh
# The whole spike's tests: the composer against the fixtures, the actor table, and the C API
# from C. Optimised, as the bench is.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"
cargo test --release -p actors-core -- --nocapture --test-threads=1
"$client_dir/api_test" "$ACTORS_FIXTURES/mobs"
