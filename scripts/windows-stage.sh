#!/usr/bin/env bash
# Stage just what the Windows runner executes and reads, after build-windows.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

stage=$1
"$here/scripts/content.sh"
mkdir -p "$stage/content"
cp "$(server_binary windows)" "$(client_binary windows)" "$(variant_dir windows)/core-test.exe" "$stage/"
# The visit's sets, and the ones the pins read: the ground's, and `test` for the noise's.
for set in base short-view-distance new-ground trial-slate-house test; do
    cp -R "$(content_dir "$set")" "$stage/content/"
done
