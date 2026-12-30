---
date: 2026-12-29
read_if:
  - you bound work by a count and time it to set the limit
refs:
  - core/src/content/buildings.rs#MAX_BUILDING_CHECK_VOXELS
---

# L-6VFAUS7AFC64SNP5 What a voxel costs to check varies about fivefold with the building's shape

## Observation
Files of nearly the same number of voxels differed about fivefold in the time their checks took, by the building's shape: wide rooms with low storeys cost the most, high narrow ones the least. A limit first set by timing one shape let others through that took far longer.

## Why it matters
A limit on a count holds down the time only once the dearest shape within it has been looked for and timed.
