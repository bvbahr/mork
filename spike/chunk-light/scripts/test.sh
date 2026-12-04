#!/bin/sh
# Runs the core's tests for both chunk edges, optimised: the property tests relight whole worlds.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"
cargo test --release -p chunk-light-core
cargo test --release -p chunk-light-core --features edge32
