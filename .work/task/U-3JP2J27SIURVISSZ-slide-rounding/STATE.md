---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - No slide or fall leaves a body overlapping a solid voxel by the core's own overlap test, in every direction and at every offset a chunk has, shown by a test that fails without the fix
  - 'What bodies did before is otherwise unchanged: they rest, step up a ledge and stop at walls as they did, and the replays and scenario tests hold'
---

# task/slide-rounding

## Purpose
A player or a zombie never ends a step inside a block, from where the next step would carry it on through the wall.

## Scope
In: the rounding of `Collider::slide` against `Collider::overlaps` (core/src/movement.rs), and every other place in the shared step that works out a layer on its own.
Out: the reduced tier, whose prototype found the fault (proto/tiers-reduced, f259a970).

## Context & constraints
- `slide` asks of layers up to `floor_layer((at + above) + delta - SKIN)`, while the place it ends at is judged by `(at + delta) + above`. The two sums can round to either side of a layer, so a box ends in a layer never asked about. The next slide starts beyond that layer and walks on in. 4 of 110,103 walked places in the prototype ended so, none after the sums were made alike.
- The step is shared by the server, the prediction and the replays, so all change at once.

## Next
A coder on task/slide-rounding once a slot is free (shelf briefs/slide-rounding-coder.md); then a review, the merge, and the same lines leave tiers step 8a.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
