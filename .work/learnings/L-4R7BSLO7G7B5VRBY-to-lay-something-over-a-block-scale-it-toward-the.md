---
date: 2026-12-23
read_if:
  - drawing a mark, an outline or a decal over terrain
refs:
  - client/src/block_mark.c
---

# L-4R7BSLO7G7B5VRBY To lay something over a block, scale it toward the eye

## Observation
A mark grown a little past the block it lies on goes under the neighbouring blocks' faces, so its edges vanish wherever another block touches. Scaling it toward the eye instead leaves every point on the same line of sight and only brings it nearer, and it stays whole.

## Why it matters
The first way looks right on a block that stands alone, which is how one tends to try it, and fails on a wall or the ground.
