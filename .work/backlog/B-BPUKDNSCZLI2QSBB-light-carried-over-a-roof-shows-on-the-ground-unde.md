---
created: 2026-12-29
---

# B-BPUKDNSCZLI2QSBB Light carried over a roof shows on the ground under it, where a roof meets a hillside

## Why
A light carried over a roof that meets a hillside can show on the ground under the roof, and stop there at a straight edge. The client knows a facet's plane and the voxels about the point. It does not know which of them the point can be seen from, so a lit voxel over the roof counts as long as one of them lies before the plane.

Found by a review of `task/never-darker`, by reading and not in a picture. The parent has shapes of this kind too: over 1,600 random scenes of blocks, roofs and holes on natural ground, light carried in the hand is drawn a level or more with none within a voxel at 0.0003% of the points, and steps past 3 levels fell from 0.87% to 0.0009% on slopes and from 0.58% to 0.0019% on ground that leans out.

Two shapes, `depth` in voxels, a light of level 13 in the hand:
- **A roof with a row of blocks on its end.** Depth `x - 8.125 + (y - 8) / 8` below y = 8 and `x - 8.125 - 2 (y - 8)` over it; a roof at y = 7 for x up to 7; blocks at x = 7, y = 8 for z from 9; the light at (8, 8, 9). At (8.28, 6.75) the ground has 9.75 levels just before z = 9 and 0 just past it. The sim has none there.
- **A ceiling against a wall with a slight bend.** Depth `x - 8.25 + max(y - 6, z - 10) / 32`; a ceiling at y = 7 for x up to 7; the light at (7, 6, 10). At (8.234, 6.5, 10.5) the side that leans out has 9.95 levels and the upright one 4.94: a line of 5 levels across the bend.

## Done-when
- Both shapes are tests, and neither has a step of a level or more that the sim's light has not
- Nothing is drawn darker than the sim for it, and it costs a carried light on open ground no more

## Notes
- The rule is `ground_level` in client/src/terrain.c, its mirror in core/src/world/mesh/tests.rs. D-SCEBTDIM2QP6WKIN says why it reads voxels and one plane.
- A fourth rule on top of the three was turned down (the coordinator): mend it by something simpler, or by telling the shader more of the ground, as B-ICXWFGD3AWBXNLRP would.
