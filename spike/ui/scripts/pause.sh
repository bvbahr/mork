#!/bin/sh
# External-stall check: runs a well-behaved, busy UI and, once it has loaded, pauses the whole
# client 20 times for 30 ms each, 100 ms apart, as a descheduled or swapping client would be. The
# UI must stay up: the log must hold no `ui script:` line. `pause.sh <out dir> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
out=$1 variant=${2:-normal}
render_shots "$variant" "$0" "$@"
mkdir -p "$out"
script="$here/scripts/adversarial/legit_busy.$script_ext" log="$out/pause.log"
# shot.sh becomes the client, so this is its pid. It is asked for its shot once the stalls are
# over; the seconds only bound a run that never loads.
start_logged "$log" "$here/scripts/shot.sh" "$variant" "$out/pause.png" --script "$script" --seconds 60
client=$!
log_wait "$log" "panel: loaded $script" 1 30 \
    || { echo "pause: FAILED, the client never loaded $script; see $log"; exit 1; }
# The sleeps are the stalls and the time between them, not waits.
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    kill -STOP "$client"
    sleep 0.03
    kill -CONT "$client"
    sleep 0.1
done
ask_for_shot "$client"
wait "$client"
if grep -q -e '^ui script:' "$log"; then
    grep -e '^ui script:' "$log"
    echo "pause: FAILED"
    exit 1
fi
echo "pause: ok"
