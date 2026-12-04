#!/bin/sh
# Prints the client's resident memory once a second while it runs one script headless, to show
# whether client-side state keyed by script data grows. `rss.sh <out dir> <script> <frames>`
set -eu
out=$1 script=$(realpath "$2") frames=$3
here=$(cd "$(dirname "$0")/.." && pwd)
name=$(basename "$script" .janet)
mkdir -p "$out"
"$here/scripts/shot.sh" normal "$out/$name-rss.png" --script "$script" --frames "$frames" > "$out/$name-rss.log" 2>&1 &
sleep 1
pid=$(pgrep -n -x ui-spike)
while kill -0 "$pid" 2>/dev/null; do
    grep VmRSS "/proc/$pid/status" 2>/dev/null || true
    sleep 1
done
wait
