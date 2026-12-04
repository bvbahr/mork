#!/bin/sh
# Hot-reload check: starts on a runaway script, swaps in one that does not parse, then the real UI,
# while the client runs headless. The log should show the stop, the parse error, then nothing
# more, and the shot the Inventory window. `reload.sh <out dir> [variant]`
set -eu
out=$1 variant=${2:-normal}
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
script="$out/reload.janet"
cp "$here/scripts/adversarial/infinite_loop.janet" "$script"
# About 2000 frames a second headless, so this runs for a few seconds.
"$here/scripts/shot.sh" "$variant" "$out/reload.png" --script "$script" --frames 8000 > "$out/reload.log" 2>&1 &
client=$!
sleep 1
printf '(defn ui [vm]\n' > "$script"
sleep 1
cp "$here/ui/main.janet" "$script"
wait "$client"
grep -e '^ui script:' "$out/reload.log" || true
