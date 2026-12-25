# Plan: task/map-squares

1. **The bound, on paper** (DESIGN.md here, by a planner, then reviewed). It counts everything one square's build may do and hold, and says which of the two ways to a smaller worst square is taken. It names the square that costs the most, so that it can be built and timed. Its result may be that pace and waits change.
2. **Countries, places and links,** with content's keys and what is refused at load.
3. **Roads and tunnels,** with the ground's depth at a node, and every tunnel tested on the final ground.
4. **The worst square on the reference machine,** beside normal chunk generation. The limit and what would disprove it are written before the first run.

If 4 does not fit, the pace is set anew. If a player's wait then passes what a join may take, the slice settles it, and a longer patience is the owner's to say.

## Verification
- *Bound*: a test counts nodes, steps and list entries while squares are built, the costliest one among them, and fails past the bound.
- *Same everywhere*: hashes of squares near the start and at the world's end, checked by CI on Linux and Windows, in debug and release, and with neighbours asked for in different orders.
- *Content*: one refused entry for each rule under "Refused at load".
- *Tunnels*: cover, floor and room for every tunnel of a fixed set of seeds, on the final ground.
