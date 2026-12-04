#!/bin/sh
# Runs every adversarial script headless in the given build (asan by default) and reports how each
# ended. Each must leave the client drawing: the shot is taken and the client exits cleanly within
# its wall-clock cap. A script asks for extra client flags with a line `# client flags: ...`.
# `adversarial.sh <out dir> [variant]`
set -eu
out=$1 variant=${2:-asan}
here=$(cd "$(dirname "$0")/.." && pwd)
# Enough frames, at headless speed, for the VM thread to spend its CPU budget and be judged.
frames=3000
cap_seconds=120
mkdir -p "$out"
failed=0
for script in "$here"/scripts/adversarial/*.janet "$here"/scripts/adversarial/*/*.janet; do
    name=$(echo "${script#"$here"/scripts/adversarial/}" | tr / _)
    name=${name%.janet}
    log="$out/adv-$name.log"
    flags=$(sed -n 's/^# client flags: //p' "$script")
    # shellcheck disable=SC2086 # the flags are words on purpose
    if timeout -s KILL "$cap_seconds" "$here/scripts/shot.sh" "$variant" "$out/adv-$name.png" \
        --script "$script" --frames "$frames" $flags > "$log" 2>&1 && [ -s "$out/adv-$name.png" ]; then
        verdict="client ok"
    else
        verdict="CLIENT FAILED"
        failed=1
    fi
    echo "$name: $verdict: $(grep -m1 -e '^ui script:' "$log" || echo 'no script error')"
done
exit $failed
