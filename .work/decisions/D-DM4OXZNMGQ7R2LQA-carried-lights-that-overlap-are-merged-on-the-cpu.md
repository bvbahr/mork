---
status: accepted
date: 2026-12-10
read_if:
  - you change how carried lights are drawn or merged
  - you add a light source the client draws as a grid
refs:
  - core/src/replica/lights.rs#merged_groups
  - core/src/replica/lights.rs#merge_grid
  - client/src/carried.c
---

# D-DM4OXZNMGQ7R2LQA Carried lights that overlap are merged on the CPU into one grid, not binned on the GPU

## Context
Seven glowsticks carried in view cost terrain 9.3 to 10.1 ms and the frame 18 to 19 ms at p99 on the reference machine, against 7 and 14 (task/glow-shade). The owner chose merge-on-cpu over GPU binning (crowd-fix).

## Decision
Lights of exactly one colour merge when the box of voxels they light fits one grid, grouped greedily from a crowd's edge, the merged grid centred on that box and voxel-wise the brightest of its lights, so the picture is exactly the lights drawn apart while the GPU shades fewer grids. It is done on the API thread at the end of a pump that changed a light, into a third buffer per slot.

## Why
A grid covering the view costs terrain about the same whatever it holds, so fewer grids is what the GPU feels; merging on the CPU keeps the shader unchanged and the result exact, where binning would add a pass and its memory on the GPU.

## Consequences
- The session block is 876 KB larger (owner, session-876k: accept).
- Seven carriers sit at the budgets rather than inside them; making a view-covering grid cheaper on the GPU is B-WW25B7AYDF52GNDP (owner, seven-at-line: merge-then-gpu).
