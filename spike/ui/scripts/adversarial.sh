#!/bin/sh
# Runs every adversarial script with no player in the given build (asan by default), one per core, and
# reports how each ended, sorted by name. `adversarial.sh <out dir> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
out=$1 variant=${2:-asan}
render_shots "$variant" "$0" "$@"
mkdir -p "$out"
status=0
ls "$here"/scripts/adversarial/*."$script_ext" "$here"/scripts/adversarial/*/*."$script_ext" 2> /dev/null |
    xargs -P "$(nproc)" -n 1 "$here/scripts/adversarial_one.sh" "$out" "$variant" \
    > "$out/adversarial.txt" || status=1
sort "$out/adversarial.txt"
exit $status
