---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - No slide or fall leaves a body overlapping a solid voxel by the core's own overlap test, in every direction and at every offset a chunk has, shown by a test that fails without the fix
  - A size with no room for rounding, a box of whole voxels and two skins across or up, is refused at load with a reason a modder can act on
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
Re-scoped on 2026-12-23, after its one fix round and verification left two open (shelf briefs/slide-rounding-verify-result.md). A box of whole voxels and two skins has no place that rounding cannot put in the next layer, so no rule of the step can hold for it: such sizes are refused at load, a new criterion. And a push back asks about solid voxels only, since a ladder's top over the head is not in its way. Then one review of what this adds, and the merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 1a98c79e: the slide's layers are summed as `overlaps` sums them, a push back takes a new layer only if it is empty, and a box that crosses a chunk's border is held to the layers it was clear in. Sweeps of 100,000 tries, over borders too, fail without each part. No golden moved; check, analysis and the suite pass. A step within a chunk costs what it did, one over a border some 25 ns more.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
