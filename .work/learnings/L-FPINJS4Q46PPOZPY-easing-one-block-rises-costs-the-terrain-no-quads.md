---
date: 2026-12-23
read_if:
  - you estimate what slopes or other smoothing of the ground cost to draw
refs:
  - core/src/world/mesh.rs#riser
---

# L-FPINJS4Q46PPOZPY Easing one-block rises costs the terrain no quads

## Observation
On generated ground, runs of 5 drew 3 to 4 % fewer quads than square ground: the sides the slopes hide outnumber the risers they add.

## Why it matters
The fear that slopes multiply the terrain's quads is unfounded on such ground. The cost is in the mesh job, 1.6 to 1.75 times a flat one's there, and not in the drawing.
