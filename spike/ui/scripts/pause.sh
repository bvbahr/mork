#!/bin/sh
# External-stall check: runs a well-behaved, busy UI and, once it has loaded, pauses the whole
# client 20 times for 30 ms each, 100 ms apart, as a descheduled or swapping client would be. The
# UI must stay up: the log must hold no `ui script:` line. `pause.sh <out dir> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
out=$1 variant=${2:-normal}
render_shots "$variant" "$0" "$@"
mkdir -p "$out"
script="$here/scripts/adversarial/legit_busy.janet" log="$out/pause.log"
# shot.sh becomes the client, so this is its pid. It runs well past the 2.6 s of stalls after a
# load that a busy host may hold up for a second or two.
"$here/scripts/shot.sh" "$variant" "$out/pause.png" --script "$script" --seconds 6 > "$log" 2>&1 &
client=$!
waitfor --file "$log" --contains "panel: loaded $script" --timeout 20s > /dev/null \
    || { echo "pause: FAILED, the client never loaded $script; see $log"; exit 1; }
# The sleeps are the stalls and the time between them, not waits.
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    kill -STOP "$client"
    sleep 0.03
    kill -CONT "$client"
    sleep 0.1
done
wait "$client"
if grep -q -e '^ui script:' "$log"; then
    grep -e '^ui script:' "$log"
    echo "pause: FAILED"
    exit 1
fi
echo "pause: ok"
