---
phase: execute
parent: U-QK36SQWLGL4C4XC2
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - A pure core module derives sloped cells (four fixed-point corner rises and a diagonal) from blocks per the slice's DESIGN.md model, with unit tests of eligibility, shared corners, terraces, residual steps, two-block walls and maximum length across chunk edges and corners
  - It answers the highest surface over a footprint and the height and normal under a point, from the canonical triangles, with rounding specified and unknown terrain kept unknown
  - Blocks declare ramp length and which slopes they take as required, typed, validated fields; validation refuses a nonzero length outside test fixtures (the activation gate), and every shipped block states 0
  - The combined read radius (slope classification and side trims added to the farthest actor and ray reads) is derived, enforced as a cap, held against residency, prediction readiness and remesh, and tested with maximum actor reach and maximum ramp length together; any change it forces to a settled bound is raised to the owner, not made
  - Play with shipped content is unchanged; the structural and protocol digest changes are stated in the task's Evidence
---

# task/ramps-model

## Purpose
The core slope module of slice/ramps (PLAN step 1): the model, block fields, queries and the read radius, inert until the slice's tracer opens the gate.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
The hold is lifted (owner, 2026-12-21). The coder role brings task/ramps-model (3756f743) up to main and derives the cap from the loaded content, movement and aim guaranteed (the reach sheet's answers, in the slice's Context), the gate still closed; then the reviewer's verify of the second-round proof fixes and of the cap, and the merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
