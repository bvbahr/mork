---
date: 2026-12-23
read_if:
  - walking a box of voxels to prove it clear
refs:
  - core/src/replica/beams.rs
---

# L-7AAME2ZX64C5IHH4 A signed voxel index cast to usize can wrap into an empty range, which reads as all open

## Observation
A box partly outside the walked volume gave a negative start; cast to `usize`, the range was empty, no voxel was read, and the proof said clear.

## Why it matters
A conservative proof must fail when it reads nothing. Clamp or refuse in signed arithmetic before the cast.
