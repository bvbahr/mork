#!/bin/sh
# Runs every adversarial script headless in the given build (asan by default) and reports how each
# ended. Each must leave the client drawing: the shot is taken and the client exits cleanly.
# `adversarial.sh <out dir> [variant]`
set -eu
out=$1 variant=${2:-asan}
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
failed=0
for script in "$here"/scripts/adversarial/*.janet; do
    name=$(basename "$script" .janet)
    log="$out/adv-$name.log"
    if "$here/scripts/shot.sh" "$variant" "$out/adv-$name.png" --script "$script" --frames 20 > "$log" 2>&1 \
        && [ -s "$out/adv-$name.png" ]; then
        verdict="client ok"
    else
        verdict="CLIENT FAILED"
        failed=1
    fi
    echo "$name: $verdict: $(grep -m1 -e '^ui script:' "$log" || echo 'no script error')"
done
exit $failed
