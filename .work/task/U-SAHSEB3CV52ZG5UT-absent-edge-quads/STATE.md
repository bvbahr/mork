---
phase: finalize
parent: U-QK36SQWLGL4C4XC2
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - One test meshes a cap over 0 on marked ground beside an absent slot and checks the stored quads up to the border with the missing chunk; it fails when a mesh is left open there.
---

# task/absent-edge-quads

## Purpose
A sloped mesh left open toward a chunk its job does not hold is caught by a test, before slice/ramps opens its gate.

## Scope
In: one test of the stored sloped quads at that border.
Out: any change to the mesher; a fault it finds is reported.

## Context & constraints
The gate for slopes is closed on main, so nothing a player sees depends on it yet.

### Origin
Promoted from backlog: B-2B4NXF3M3A2PO6S5 Nothing tests the sloped quads a mesh stores beside a chunk its job does not hold

### Why
Two tests stop short of it. `a_marked_edge_beside_an_absent_neighbour_stays_down` asks the job's slots for corners, not for quads, and `judged` in the crack tests passes over every point that touches a chunk without a mesh. So a mesh left open toward missing ground would pass.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
- core/src/workers.rs, core/src/world/mesh/tests/sloped.rs
- One test does for both: mesh_chunk with a cap over 0, marked ground and an absent slot, its stored quads checked up to the border with the missing chunk. Before slice/ramps opens the gate (step 6).


## Next
Dropped, not merged: the slopes it tests are switched off and come out with slice/faceted-ground (D-BBQJOQ6UQIO44Q34). The branch task/absent-edge-quads (4f4321f9) stays until the owner says otherwise.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Built in 4f4321f9 (task/absent-edge-quads): sloped_ground_leaves_no_edge_open now judges the points up to the absent chunk, each of the six in turn, at runs 1, 5 and MAX_RUN. Ground counted a voxel too high there leaves 16 points open and fails it; the old test passed with that fault. The slopes are stone's own, not marked ones: a mark only changes the run. It goes through the tests' Scene::mesh, which repeats mesh_chunk, so a fault in mesh_chunk's own laying or storing is not seen. check, analysis and the suite pass (2173). The review found nothing.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: a corner beside a chunk no job holds never rises, so what closes a mesh at that border is mostly the ground's side faces (dropped: it goes with the slopes)
- [x] backlog: the coarse levels are not judged beside an absent chunk (dropped: it goes with the slopes)
