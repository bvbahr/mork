---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - a carried point light floods a grid from its carrier's eye voxel (with pooled copies for coarse steps) and an actor light covers a body's voxels; the flood equivalence, wall, pooled-copies and actor-light tests pass
  - the core keeps MAX_ACTORS light slots in the session block, filled by worker jobs with fixed inputs and whole publication; the slot tests PLAN §3 lists pass (late and out-of-order completion, a carrier moving, a wall placed, an actor replaced or gone, a release, remote_actors full, a carrier outside the frustum)
  - the client mirrors the slots to the GPU and its terrain and actors are never darker than without them (the CPU never-darker test over fine and coarse faces and actors' bodies); by day a glowstick adds light only where it is brighter than the sky; actors in a cave are as dark as the cave
  - no heap across steady pumps while carriers move, nor across a load, a release and the workers' completions; the session footprint counts the slots; the C API test reads the slots and their bounds
  - shots by night with and without the glowstick, an actor in the cave among them, linked through dert; the perf line PLAN §3 asks for, measured on the reference machine; CI green on both jobs
---

# task/glow

## Purpose
Night task 3 (slice/night PLAN §3, DESIGN part 3), a tracer: the wielded glowstick lights the dark around its carrier on every client, and actors are lit where they stand.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
