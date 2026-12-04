#!/bin/sh
# Builds the core and the bench, optimised.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"
cargo build --release --workspace
