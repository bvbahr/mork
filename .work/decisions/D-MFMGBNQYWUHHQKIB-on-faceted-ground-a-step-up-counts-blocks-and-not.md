---
status: accepted
importance: structural
date: 2026-12-28
read_if:
  - you change what a body steps up onto on natural ground, or a kind's step_height
  - you find a single block that stops a walk, or a double one that doesn't
refs:
  - core/src/movement/facets/step.rs#step_up
  - core/src/movement/facets/cells.rs#levels
  - core/src/movement/facets/reach.rs#counts_blocks
---

# D-MFMGBNQYWUHHQKIB On faceted ground a step up counts blocks and not height, and a hanging block counts as two

## Context
One block up is walked and two are a wall (D-4DJW22T654YXHX4K). On natural ground with slanted facets, a block placed on the grass stands 0.25 to 0.75 m up, by where the slope runs through the grid. The owner wants such a block walked up all the same (sheet rough-ground, D-BBQJOQ6UQIO44Q34).

## Decision
For a kind whose step_height is a voxel or more, a step up onto or off natural ground counts blocks and not height: how many naturally filled voxels were built above the ground, or dug below it. One more is walked, two more are a wall, whatever the rise comes to, as long as it is under two voxels.

The owner, 2026-12-25 (sheet hanging-blocks): a block that hangs over open air, with nothing under it, counts as two and isn't walked up.

Where a cut or built face is in it, a rise within the kind's step_height is walked as well, but never from the ground onto a second block. A kind with a lower step goes by the rise alone, as before.

## Why
- No single height does it. In the trial 0.6 m failed 27 to 31 % of single blocks, and 0.75 m still failed 3 to 7 % of them and let 3 to 7 % of double ones through.
- Counting as if the ground itself were cubes fails too: at 27 degrees natural ground climbs a voxel every other step, so a block on a slope would count as two.
- Levelling the ground round a placed block would change what the owner said yes to.
- Letting a hanging block count as one would open shelves and sills to a walk.

## Consequences
- A wall is two blocks on any slope, and players and mods can rely on it.
- A single block that bridges a small hollow can stop a walk even where it looks low. The owner accepts it, and a jump often gets a player over.
- Where a voxel that the count needs isn't held, there is no step.
- The floor's level is asked of the voxels under the feet. The cell that a sweep names isn't enough: at a cell's border it isn't the voxel that was dug.
- A counted step can lift a body by nearly two voxels in a tick, so what tells a step from a teleport has to allow that (D-BWD3ZZNLOFHRNKOO).
