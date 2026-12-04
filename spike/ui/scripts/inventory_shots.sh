#!/bin/sh
# Shoots the inventory and HUD in the states the owner judges them by:
# `inventory_shots.sh <out dir>`. Each shot is its own client run, all at once under one X server.
# Places are cells of the seeded inventory, as `grid:x:y`, or items by their seeded ids, as
# `item-n`: 26 is the planks on the floor.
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
# The pistol, and where it can go: each place with its handling time, the worn slots refusing it.
shoot selected --open-inventory --click pockets:0:0
shoot tooltip --open-inventory --hover pockets:2:0
shoot menu --open-inventory --menu pockets:2:0
# The pistol over free backpack cells: it fits.
shoot fits --open-inventory --drag pockets:0:0,backpack:3:3
# The rifle over the pockets, three cells deep: it is blocked.
shoot blocked --open-inventory --drag backpack:0:0,pockets:4:1
# Ten shells over eighteen: six join the stack.
shoot merges --open-inventory --drag backpack:6:1,pockets:2:0
# The planks turned to lie along the crate's empty row.
shoot rotated --open-inventory --rotate --drag backpack:1:0,crate:3:3
# Half the full stack of shells dropped on a free cell.
shoot split --open-inventory --half --drop pockets:3:0,pockets:5:1
# A stack's worth of planks off the floor, over the backpack.
shoot pile --open-inventory --drag item-26,backpack:3:3
# Beans over the floor join its row of beans; the pistol over it takes a row of its own.
shoot pile-joins --open-inventory --drag backpack:7:0,floor
shoot pile-row --open-inventory --drag pockets:0:0,floor
# A double-click moves the planks across, by the quickest way, and the move takes its time:
# shot half-way, then landed.
shoot moving --open-inventory --double-click item-26 --frames 30 --seconds 1.0
shoot moved --open-inventory --double-click item-26 --frames 30 --seconds 3.0
# What the find box does not match is dimmed.
shoot find --open-inventory --type find,can
# The keyboard: Tab and the arrows to a row of the floor, Space to select it.
shoot keyboard --open-inventory --keys tab,down,down,space
shoot hud --stats
wait
for log in "$out"/*.log; do
    if grep -q "gesture:\|ui script:" "$log"; then
        echo "$(basename "$log" .log): $(grep "gesture:\|ui script:" "$log" | head -1)"
    fi
done
echo "shots in $out"
