#!/bin/sh
# Shoots the inventory and HUD in the states the owner judges them by: `inventory_shots.sh <out dir>`.
# Each shot is its own client run, all at once under one X server.
set -eu
[ -n "${SHOT_DISPLAY:-}" ] || exec "$(dirname "$0")/xvfb.sh" "$0" "$@"
out=$1
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out"
cd "$here"

shoot() {
    name=$1
    shift
    "$here/scripts/shot.sh" normal "$out/$name.png" --script ui/inventory.janet --hud ui/hud.janet "$@" \
        > "$out/$name.log" 2>&1 &
}
shoot open --open-inventory --stats
shoot tooltip --open-inventory --hover pockets-1
shoot menu --open-inventory --menu pockets-0
shoot drag --open-inventory --drag pockets-0,pockets-7
shoot moved --open-inventory --drop pockets-0,pockets-7
shoot backpack --open-inventory --click equipped-4
shoot hud --stats
wait
for log in "$out"/*.log; do
    if grep -q "gesture:\|ui script:" "$log"; then
        echo "$(basename "$log" .log): $(grep "gesture:\|ui script:" "$log" | head -1)"
    fi
done
echo "shots in $out"
