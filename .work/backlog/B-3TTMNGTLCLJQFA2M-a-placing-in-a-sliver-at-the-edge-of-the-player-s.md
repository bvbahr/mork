---
created: 2026-12-07
---

# B-3TTMNGTLCLJQFA2M A placing in a sliver at the edge of the player's own box is denied

## Why
The server judges bodies from exact positions, so placing a block in the thin gap beside the player's own box is refused as Occupied.

## Notes
core/src/build.rs: a placing is Occupied when any actor's box stands_in the voxel at its exact position, so a box that overlaps the voxel by a sliver denies the placing though the player sees room. Settle the tolerance with movement: allow an overlap below a bound of the mechanism, or push the box out when the block lands.
