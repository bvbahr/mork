---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the client eases its eye and each doll's root over a step-up of up to one voxel, client-side only; the sim's and the wire's positions are unchanged, and a fall or teleport is not eased
  - an existing client or replica test is extended (no new server test, no wall-clock assertion) to show the eased height rises monotonically to the stepped height within the easing time in simulated frames, and that a teleport is not eased
  - shots or a short clip of a step in first person and on a doll, linked through dert, for the owner's feel call; check, the suite and CI green
---

# task/step-ease

## Purpose
A grounded actor's voxel step-up reads as a smooth rise in first person and on a doll, not a 0.5 m jolt, with the sim's position exact

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-7AZEEEXAFBYLJYC2 The eye and the body ease up a stepped voxel instead of jumping 0.5 m

### Why
A grounded actor steps up a voxel in one tick (D-4DJW22T654YXHX4K), so the eye and the body jump 0.5 m at once; a step reads as a jolt in first person and on a doll.

### Notes
- Smooth the client's eye and the doll's root over the step, on the client only: the sim's position stays exact.
- Check first whether the client already eases it.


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
