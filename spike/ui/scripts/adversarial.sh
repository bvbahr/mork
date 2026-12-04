#!/bin/sh
# Runs every adversarial script headless in the given build (asan by default), one per core, and
# reports how each ended, sorted by name. `adversarial.sh <out dir> [variant]`
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
if [ -z "${SHOT_DISPLAY:-}" ]; then exec "$here/scripts/xvfb.sh" "$0" "$@"; fi
out=$1 variant=${2:-asan}
mkdir -p "$out"
status=0
ls "$here"/scripts/adversarial/*.janet "$here"/scripts/adversarial/*/*.janet |
    xargs -P "$(nproc)" -n 1 "$here/scripts/adversarial_one.sh" "$out" "$variant" \
    > "$out/adversarial.txt" || status=1
sort "$out/adversarial.txt"
exit $status
