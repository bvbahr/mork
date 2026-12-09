---
created: 2026-12-09
---

# B-OZ6LMGI4EJ3UCC3D A player spawns on its own column, not on the highest ground under its collider

## Why
A player spawns on its own column's surface height, though its collider is wider than a voxel, so one spawned on a slope or beside a rise stands on a higher neighbour (server/src/actors.rs#spawn_state). The pitch scenario's first seats stood on uneven ground for it.

## Notes
- From task/pitch.
