---
created: 2026-12-23
---

# B-PZGGUBA2H4EBOI2P The aimed block's mark follows the full voxel on a slope

## Why
The mark is laid on the voxel's edges. On natural ground the drawn surface is a facet and not the voxel's, so the outline is a whole cube that stands partly out of the slope or under it. Its buried part is drawn wherever something is before it (`hidden_pipeline`, client/src/block_mark_render.c), so it shows through a zombie or a wall in front as well as through the ground.

## Done-when
- On a slope the mark shows what one blow takes, in pictures the owner has seen
- The buried part of the outline shows through ground only

## Notes
Found by task/aim-highlight. The new ground is on main since d8aeb9d69 (2026-12-30), so nothing holds this any more. The mark is on the one block that is dug, a sliver's owner included (`aim_mark_is_the_one_block_dug_on_slopes_slivers_cuts_and_walls`).
