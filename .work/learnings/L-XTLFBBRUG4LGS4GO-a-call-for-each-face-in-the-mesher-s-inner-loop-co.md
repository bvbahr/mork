---
date: 2026-12-23
read_if:
  - you add a check or a case to the mesher's loop over faces
refs:
  - core/src/world/mesh.rs
---

# L-XTLFBBRUG4LGS4GO A call for each face in the mesher's inner loop costs about 3 % of the mesh job even where it does nothing

## Observation
The first form of the slopes called out for every face. Ground without a slope paid about 3 % of its whole mesh job for a call that returned at once.

## Why it matters
Ask once for the chunk or the row whether the case can arise, and keep the loop as it was where it cannot.
