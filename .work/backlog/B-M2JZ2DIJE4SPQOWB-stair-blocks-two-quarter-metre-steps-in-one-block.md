---
created: 2026-12-17
---

# B-M2JZ2DIJE4SPQOWB Stair blocks: two quarter-metre steps in one block, a slice of their own

## Why
The owner moved stair blocks out of horde (drive-calls/2026-12-17-stair-blocks, defer): their geometry and quad contracts must be agreed with the ground's (slice/ramps then, facets now), and the draft stopped on verification with a crack where a stair meets coarser terrain. Horde's packs climb whole-block staircases meanwhile.

## Done-when
- Stair blocks' geometry, rest query and quads agree with those of facets and slanted blocks (`core/src/world/mesh.rs#Quad`), with no crack where a stair meets coarser terrain
- Zombies and players climb and descend them, in the course flow's 4b would have held

## Notes
- The contracts draft and its two reviews are on branch draft/stair-blocks (6c213e72, 0e76b35d) and on the sheet's folder (contracts-draft.md, verification.md).
- Ramps are stopped (the owner, 2026-12-23), and natural ground is facets on main since 2026-12-30. A stair block is built against the facets' step and quads and beside the slanted blocks of task/roof-shape.
- Was flow's steps 3a–3c.
- A stair block is four palette ids, one per facing (owner, 2026-12-17); the draft above holds the choice.
- From slice/ladder, there to build on: the block shape (values 5 to 8 are free), the expansion of an entry into its facings, a shape byte per voxel in the light volume, and the ladder pages' panel bit. Each oriented block costs four of the 64 palette ids.
- The bit places in this draft are old. Since task/ramp-draw its seven bits are the quad's field, bits 6 to 12, and a cell beside a stair must stay square.
