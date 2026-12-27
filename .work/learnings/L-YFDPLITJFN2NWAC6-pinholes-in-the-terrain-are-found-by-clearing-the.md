---
date: 2026-12-26
read_if:
  - you look for cracks or holes in drawn terrain
  - you compare two ways of meshing by their pictures
refs:
  - core/src/world/mesh.rs
---

# L-YFDPLITJFN2NWAC6 Pinholes in the terrain are found by clearing the picture to magenta and counting lone clear pixels

## Observation
With the picture cleared to magenta before the world is drawn, a hole is a lone clear component of a few pixels in the world target's own pixels, and a small script counts them. In the views sampled on 2026-12-16 this told merged faces from unmerged ones where looking at the screen could not: 3 against 0 at chunk borders, 5 against 0 at level borders, 33 against 14 on a ridge.

## Why it matters
- The eye has to stand in open air: from inside rock the culling of facing sides shows holes that are none.
- Two meshings are only compared once the eye has settled in place. After a flight the terrain that has arrived differs, by thousands of pixels in one pair. A settled view repeats to the pixel.
- The same view at twice the target tells a real opening, which grows, from a gap of one sample, which goes.
