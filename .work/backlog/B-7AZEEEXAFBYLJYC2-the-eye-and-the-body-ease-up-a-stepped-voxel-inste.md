---
created: 2026-12-09
priority: '3'
---

# B-7AZEEEXAFBYLJYC2 The eye and the body ease up a stepped voxel instead of jumping 0.5 m

## Why
A grounded actor steps up a voxel in one tick (D-4DJW22T654YXHX4K), so the eye and the body jump 0.5 m at once; a step reads as a jolt in first person and on a doll.

## Notes
- Smooth the client's eye and the doll's root over the step, on the client only: the sim's position stays exact.
- Check first whether the client already eases it.
