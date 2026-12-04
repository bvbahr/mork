#!/bin/sh
# Bound on abandoned VMs: saves a script that hangs inside one C call four times over, then the
# real UI. The log must show three abandonments and no fourth; the shot shows the last good list,
# greyed out, under "UI scripts are off". `abandon.sh <out dir> [variant]`
set -eu
out=$1 variant=${2:-normal}
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
script="$out/abandon.janet"
cp "$here/ui/main.janet" "$script"
"$here/scripts/shot.sh" "$variant" "$out/abandon.png" --script "$script" --seconds 5 > "$out/abandon.log" 2>&1 &
client=$!
sleep 0.5
for round in 1 2 3 4; do
    cp "$here/scripts/adversarial/eq_dag_hang.janet" "$script"
    echo "# round $round" >> "$script"
    sleep 0.8
done
cp "$here/ui/main.janet" "$script"
wait "$client"
if grep -q 'abandoned its thread (3 of 3)' "$out/abandon.log" && ! grep -q '(4 of' "$out/abandon.log"; then
    echo "abandon: ok"
else
    echo "abandon: FAILED, see $out/abandon.log"
    exit 1
fi
