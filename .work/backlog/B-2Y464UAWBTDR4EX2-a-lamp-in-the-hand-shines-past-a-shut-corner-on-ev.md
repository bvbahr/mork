---
created: 2026-12-28
---

# B-2Y464UAWBTDR4EX2 A lamp in the hand shines past a shut corner, on every face

## Why
A lamp in the hand lights the ground past a corner whose two sides are both shut, where the sim has it dark: up to 10.5 levels of a lamp of 13, within half a voxel of the corner. It is brighter than the sim there, never darker. Each corner of a square takes the brightest of the four voxels that meet there (D-POPK6KKQKG2YHS3Z), and nobody asks whether light gets from one to the other. So it is on every flat face, not on the new ground alone: the mirror gives 10.53 by either rule at the same point.

## Done-when
- A voxel across a corner whose two sides are shut lights neither a flat face nor natural ground past it, and nothing is drawn darker than the sim

## Notes
- The test that holds today's picture is `ground_is_lit_past_a_shut_corner_as_a_flat_face_is` (`core/src/world/mesh/tests/faceted/hand_light.rs`).
- An idea, not tried: the voxel across a corner counts only where one of the two beside it is lit. It costs no more reads. At the light's last levels an open pair is dark too, so look at the steps at its rim. The rules are `ground_level`, the nine-voxel blend and `slant_level` in `client/src/terrain.c`.
- Found by the review of task/never-darker.
