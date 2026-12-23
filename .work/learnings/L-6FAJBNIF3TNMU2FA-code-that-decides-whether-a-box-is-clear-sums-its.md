---
date: 2026-12-23
read_if:
  - you work out which layers or voxels a body touches
  - a body ends a step inside a block
refs:
  - core/src/movement.rs#Collider
---

# L-6FAJBNIF3TNMU2FA Code that decides whether a box is clear sums its edges as the overlap test does

## Observation
Two sums of the same three f32 numbers in a different order can round to either side of a voxel's edge. The slide asked of layers up to one sum, and the overlap test judged the end by the other, so about 4 of 110,000 walked places ended in a layer the slide never asked about. A chunk's border adds a third sum, since the place is stored anew in the next chunk's frame.

## Why it matters
The next step starts beyond that layer and walks on through the wall. A second way of asking whether a box is clear must add the same numbers in the same order, in the frame the place is stored in, or go through the overlap test itself.
