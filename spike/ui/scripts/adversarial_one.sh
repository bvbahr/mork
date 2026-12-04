#!/bin/sh
# Runs one adversarial script with no player and prints one verdict line; exits non-zero on
# failure. The client must take its shot and exit cleanly within the cap. A script may carry
# `# client flags: ...` for extra flags, and `# expect: ...` for text its log must hold: the client
# then runs until its log shows that text, however slow the host, and only then takes its shot.
# `adversarial_one.sh <out dir> <variant> <script>`
set -eu
out=$1 variant=$2 script=$3
. "$(dirname "$0")/env.sh"
render_shots "$variant" "$0" "$@"
# Enough for a well-behaved script to draw.
frames=200
cap_seconds=120
name=$(echo "${script#"$here"/scripts/adversarial/}" | tr / _)
name=${name%."$script_ext"}
log="$out/adv-$name.log"
flags=$(sed -n "s/^$comment client flags: //p" "$script")
expect=$(sed -n "s/^$comment expect: //p" "$script")
# A case that waits on its log is asked for its shot; its seconds only bound a case whose text
# never comes.
seconds=0
[ -z "$expect" ] || seconds=$cap_seconds
# shellcheck disable=SC2086 # the flags are words on purpose
start_logged "$log" "$here/scripts/shot.sh" "$variant" "$out/adv-$name.png" --script "$script" \
    --frames "$frames" --seconds "$seconds" $flags
# shot.sh becomes the client, so this is its pid.
client=$!
seen=true
if [ -n "$expect" ]; then
    log_wait "$log" "$expect" 1 "$cap_seconds" || seen=false
    ask_for_shot "$client"
fi
# A client still running once the cap passes after that hangs outright, and is killed. The watch
# ends on its own with the client, and holds none of this script's output open.
{ timeout "$cap_seconds" tail --pid="$client" -f /dev/null || kill -KILL "$client"; } \
    < /dev/null > /dev/null 2>&1 &
verdict="client ok"
if ! wait "$client" || [ ! -s "$out/adv-$name.png" ]; then
    verdict="CLIENT FAILED"
elif ! $seen; then
    verdict="EXPECTATION FAILED ($expect)"
fi
echo "$name: $verdict: $(grep -m1 -e '^ui script:' "$log" | cut -c1-160 || echo 'no script error')"
[ "$verdict" = "client ok" ]
