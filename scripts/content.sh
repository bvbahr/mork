#!/usr/bin/env bash
# Compiles every content set (content/sets/*.jsonnet) into the checkout's out folder and validates
# it: `content.sh`; content_dir names a set's folder. Its content folder (content_root, env.sh) then
# holds those sets alone: the folder of a set deleted or renamed since is removed, so it neither
# ships in a bundle nor answers content_dir. A set is put in place only once validated, so one that
# fails loses its folder, and a run holds $content_root.lock, so a second run waits for the first.
# Nothing reads content from the repository itself (D-4YGMDV6C6WHJW46H), so whatever reads a
# compiled set runs this first: fixtures.sh (and with it the suite, which runs that first), the build
# task (and with it the runs that build first), the bundle and the assets task. build.sh does not, so
# that the suite and a deploy, which call it, compile content once.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
cd "$here"
cargo run --quiet -p mork-content -- content/sets "$content_root"
