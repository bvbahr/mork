#!/bin/sh
# Prints the client's resident memory once a second while it runs one script with no player, to
# show whether client-side state keyed by script data grows. `rss.sh <out dir> <script> <frames>`
set -eu
. "$(dirname "$0")/env.sh"
render_shots normal "$0" "$@"
out=$1 script=$(realpath "$2") frames=$3
name=$(basename "$script" .janet)
mkdir -p "$out"
log="$out/$name-rss.log"
# shot.sh becomes the client, so this is its pid.
"$here/scripts/shot.sh" normal "$out/$name-rss.png" --script "$script" --frames "$frames" > "$log" 2>&1 &
client=$!
waitfor --file "$log" --contains "panel: loaded $script" --timeout 20s > /dev/null \
    || { echo "rss: the client never loaded $script; see $log"; exit 1; }
# The sleep is the sampling period, not a wait.
while kill -0 "$client" 2>/dev/null; do
    grep VmRSS "/proc/$client/status" 2>/dev/null || true
    sleep 1
done
wait "$client"
