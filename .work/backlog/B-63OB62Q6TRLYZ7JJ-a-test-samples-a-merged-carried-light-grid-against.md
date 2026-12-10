---
created: 2026-12-10
---

# B-63OB62Q6TRLYZ7JJ A test samples a merged carried-light grid against its lights apart and finds it never darker

## Why
D-DM4OXZNMGQ7R2LQA merges carried lights of one colour by taking their grids' maximum voxel by voxel, before the terrain shader interpolates a fine face between voxels. The maximum taken before interpolating is never below the maximum of the lights interpolated apart, and can be above it between voxels where two lights overlap (review 31, finding 1). The merge test in `core/src/replica.rs` proves the merged bytes are the voxel-wise maxima and their pooled copies, not what a face samples from them, so nothing holds the never-darker half of the claim against a later change to the merge or the sampling.

## Notes
- A test samples a merged grid as the fine and coarse paths of `client/src/terrain.c` do, at fractions between voxels, against its lights sampled apart, and asserts never darker; it may also bound how much brighter.
- The owner has yet to say whether the brightening is acceptable (drive-calls/2026-12-10-review-31, question merge-brighter). If it is not, the merge must change and the test asserts equality instead.
