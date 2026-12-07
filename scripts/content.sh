#!/bin/sh
# Compiles every content set (content/sets/*.jsonnet) into the checkout's out folder and validates
# it: `content.sh`. Nothing reads content from the repository itself (D-4YGMDV6C6WHJW46H), so the
# suite, the build and the bundle run this first; content_dir names a set's folder.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"
cargo run --quiet -p mork-content -- content/sets "$content_root"
