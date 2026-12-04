#!/bin/sh
# Prints the toolchain pinned in mise.toml; fails if it is not the mise one.
set -eu
command -v cargo | grep -q "/mise/" || {
    echo "setup: cargo is not the mise one (run through mise)" >&2
    exit 1
}
zig version
rustc --version
