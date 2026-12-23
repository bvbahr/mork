---
phase: execute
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
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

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
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
