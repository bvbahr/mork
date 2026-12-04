#!/bin/sh
# External-stall check: runs a well-behaved, busy UI and pauses the whole client 20 times for
# 30 ms each, as a descheduled or swapping client would be. The UI must stay up: the log should
# hold no `ui script:` line. `pause.sh <out dir> [variant]`
set -eu
out=$1 variant=${2:-normal}
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
"$here/scripts/shot.sh" "$variant" "$out/pause.png" --script "$here/scripts/adversarial/legit_busy.janet" \
    --frames 4000 > "$out/pause.log" 2>&1 &
sleep 1
pid=$(pgrep -n -x ui-spike)
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    kill -STOP "$pid"
    sleep 0.03
    kill -CONT "$pid"
    sleep 0.1
done
wait
grep -e '^ui script:' "$out/pause.log" || echo "pause: the UI stayed up"
