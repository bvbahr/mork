#!/bin/sh
# Bound on abandoned VMs: saves a script that hangs inside one C call four times over, then the
# real UI. The log should show three abandonments, UI scripts switched off, and no fourth; the
# shot the last good list, greyed out. `abandon.sh <out dir> [variant]`
set -eu
out=$1 variant=${2:-normal}
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
script="$out/abandon.janet"
cp "$here/ui/main.janet" "$script"
"$here/scripts/shot.sh" "$variant" "$out/abandon.png" --script "$script" --frames 12000 > "$out/abandon.log" 2>&1 &
client=$!
sleep 1
for round in 1 2 3 4; do
    cp "$here/scripts/adversarial/eq_dag_hang.janet" "$script"
    echo "# round $round" >> "$script"
    sleep 1
done
cp "$here/ui/main.janet" "$script"
wait "$client"
grep -e '^ui script:' -e '^ui supervisor:' "$out/abandon.log" || true
