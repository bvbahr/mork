---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you convert between voxels and metres
  - you size a view distance, a reach or a speed in metres
refs:
  - core/src/actors/position.rs
---

# D-IBHNQ4KHH6FS5FEP A voxel is half a metre, so a chunk is 8 m

## Context
The composer places actors in metres, and the world counts voxels in 16-voxel chunks (D-BRJGP6EVDI7UABQI). Nothing had said how big a voxel is.

## Decision
A voxel is 0.5 m, as in skelly, so a chunk's edge is 8 m and the world's 2048 voxels span 1024 m.

## Why
skelly's humanoid packs are rigged against that scale, and its play was tuned at it; a different scale would resize every rig, reach and speed the assets assume.

## Consequences
The 128 m view distance (D-CBCY4M2MH23FPM7A) is 16 chunks out. A change of scale is structural and refuses every save.
