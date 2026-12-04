#!/bin/sh
# Runs one adversarial script headless and prints one verdict line; exits non-zero on failure.
# The client must take its shot and exit cleanly within the cap. A script may carry
# `# client flags: ...` for extra flags, and `# expect: ...` for text its log must hold, which keeps
# a short run from passing a case it ended before judging.
# `adversarial_one.sh <out dir> <variant> <script>`
set -eu
out=$1 variant=$2 script=$3
here=$(cd "$(dirname "$0")/.." && pwd)
# Enough for a well-behaved script to draw; a case that needs to be judged asks for more time.
frames=200
cap_seconds=120
name=$(echo "${script#"$here"/scripts/adversarial/}" | tr / _)
name=${name%.janet}
log="$out/adv-$name.log"
flags=$(sed -n 's/^# client flags: //p' "$script")
expect=$(sed -n 's/^# expect: //p' "$script")
verdict="client ok"
# shellcheck disable=SC2086 # the flags are words on purpose
if ! timeout -s KILL "$cap_seconds" "$here/scripts/shot.sh" "$variant" "$out/adv-$name.png" \
    --script "$script" --frames "$frames" $flags > "$log" 2>&1 || [ ! -s "$out/adv-$name.png" ]; then
    verdict="CLIENT FAILED"
elif [ -n "$expect" ] && ! grep -q -F -e "$expect" "$log"; then
    verdict="EXPECTATION FAILED ($expect)"
fi
echo "$name: $verdict: $(grep -m1 -e '^ui script:' "$log" | cut -c1-160 || echo 'no script error')"
[ "$verdict" = "client ok" ]
