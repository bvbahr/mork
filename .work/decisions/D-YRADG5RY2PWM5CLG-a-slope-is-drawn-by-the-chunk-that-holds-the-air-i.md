---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you change what the mesher draws at a chunk's side, floor or top
  - a crack or a hole shows where slopes meet a chunk's border or a coarser mesh
refs:
  - core/src/world/mesh.rs#riser
  - core/src/world/slope/derive.rs#slope_by_corner
  - core/src/session.rs#page_header
---

# D-YRADG5RY2PWM5CLG A slope is drawn by the chunk that holds the air it lies in, and its raised edge is a quad of its own

## Context
Chunks are meshed apart, at different times and levels. Ground that slopes puts vertices off the lattice at their shared sides.

## Decision
- The chunk that holds the air voxel over the ground draws the slope, not the ground's chunk.
- A lifted edge is closed by a riser of its own, at a chunk's side whatever the neighbour is meshed as. No side face is ever stretched.
- Ground that is not held keeps down every corner that needs it, for all the cells that touch it, where movement answers that it does not know.

## Why
Each chunk then draws only inside its own volume: no mesh needs a neighbour's level, and no box or bound grows. A stretched side would pass a vertex of its neighbours, the T-junction whose specks were taken out before. Squaring whole cells beside absent ground would leave a fractional edge for as long as the chunk is away.

## Consequences
- A flat top stays under each slope on a chunk's floor.
- A slope can be seen from under its chunk's floor, so a run lists the sides it tilts toward as well as up.
- Meshes of different ages may show a hairline until the last of them is swapped in, and never a hole flat ground would not have.
