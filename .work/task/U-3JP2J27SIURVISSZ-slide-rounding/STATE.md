---
phase: finalize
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
Merged; harvested and closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 1a98c79e: the slide's layers are summed as `overlaps` sums them, a push back takes a new layer only if it is empty, and a box that crosses a chunk's border is held to the layers it was clear in. Sweeps of 100,000 tries, over borders too, fail without each part. No golden moved; check, analysis and the suite pass. A step within a chunk costs what it did, one over a border some 25 ns more.
- 197acbe6, after the re-scoping: a width or height within 10 x 2^-20 m of whole voxels and two skins is refused at load, all 69 content sets load, and a ladder's top overhead no longer holds a climb down. check, analysis and the suite pass (2119, 124 s); no golden moved. Its review found nothing (shelf briefs/slide-rounding-review-2-result.md).
- Merged as d1b0bcac (branch ac071888, CI 51328336110 green; main's CI 51331564076 green).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: a box's edges are summed as the overlap test sums them
- [x] backlog: standable ground for a body of whole voxels is untested
