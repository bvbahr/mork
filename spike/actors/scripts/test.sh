#!/bin/sh
# The whole spike's tests: the composer against the fixtures. Optimised, as the bench is.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"
cargo test --release -p actors-core -- --nocapture --test-threads=1
