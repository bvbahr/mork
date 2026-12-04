#!/bin/sh
# Hot-reload check: starts on a runaway script, swaps in one that does not parse, then the real UI,
# while the client runs headless. The log must show the interrupt and the parse error, then nothing
# more; the shot shows the Inventory window. `reload.sh <out dir> [variant]`
set -eu
out=$1 variant=${2:-normal}
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
script="$out/reload.janet"
cp "$here/scripts/adversarial/infinite_loop.janet" "$script"
"$here/scripts/shot.sh" "$variant" "$out/reload.png" --script "$script" --seconds 2.5 > "$out/reload.log" 2>&1 &
client=$!
sleep 1
printf '(defn ui [vm]\n' > "$script"
sleep 0.5
cp "$here/ui/main.janet" "$script"
wait "$client"
lines=$(grep -c -e '^ui script:' "$out/reload.log" || true)
if grep -q 'was interrupted after' "$out/reload.log" && grep -q 'unexpected end of source' "$out/reload.log" \
    && [ "$lines" -eq 2 ]; then
    echo "reload: ok"
else
    echo "reload: FAILED, see $out/reload.log"
    exit 1
fi
