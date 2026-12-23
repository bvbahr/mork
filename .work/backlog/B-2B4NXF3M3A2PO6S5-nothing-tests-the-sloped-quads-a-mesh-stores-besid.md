---
created: 2026-12-23
---

# B-2B4NXF3M3A2PO6S5 Nothing tests the sloped quads a mesh stores beside a chunk its job does not hold

## Why
Two tests stop short of it. `a_marked_edge_beside_an_absent_neighbour_stays_down` asks the job's slots for corners, not for quads, and `judged` in the crack tests passes over every point that touches a chunk without a mesh. So a mesh left open toward missing ground would pass.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- core/src/workers.rs, core/src/world/mesh/tests/sloped.rs
- One test does for both: mesh_chunk with a cap over 0, marked ground and an absent slot, its stored quads checked up to the border with the missing chunk. Before slice/ramps opens the gate (step 6).
