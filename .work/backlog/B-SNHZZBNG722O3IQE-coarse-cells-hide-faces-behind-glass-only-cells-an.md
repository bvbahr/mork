---
created: 2026-12-08
---

# B-SNHZZBNG722O3IQE Coarse cells hide faces behind glass-only cells and drop or inflate lamps and windows

## Why
A coarse cell is drawn whole if any voxel in it is solid (D-ZNEPML7YU2PGJMU4), glass included, so far off an opaque face behind a cell of glass is hidden, and a lamp or a window smaller than a cell is dropped or drawn a cell wide. Glass is opaque today, so nothing shows wrong yet; once glass is translucent far glass reads as a wall.

## Notes
core/src/world/mesh.rs#mesh_coarse. Decide what a cell of only transparent blocks is at a coarse level, and whether emissive blocks keep a cell's light, when translucency lands.
