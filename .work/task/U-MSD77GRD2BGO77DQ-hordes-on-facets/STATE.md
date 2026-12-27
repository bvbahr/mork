---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - on the set new-ground no zombie of a horde comes out above a building's floor, and over a tunnel each stands above its crown
  - each of 24 drawn places on natural land of at most 35 degrees gives at least one zombie, none overlapping, none moving once it stands
  - a horde that came out on a slope folds whole and comes out whole again
  - the coming-out cases on the new ground hold 0.5 ms at the 99th percentile on the reference machine
  - on a world without facets not one placed position changes
---

# task/hordes-on-facets

## Purpose
On the new ground a horde comes out by a way of its own, which starts from the topmost solid voxel: over a house that is the roof. This makes hordes come out rightly there, houses and tunnels included, and shows what it costs, before the new ground comes to main.

## Scope
In: where a horde's zombies come out on a world with `worldgen.faceted`, the tests of it, and four cases of the coming-out bench on the set `new-ground`.
Out: how the ground looks, how a body moves on it, and the planned buildings themselves (task/building-plans).

## Context & constraints
- slice/hordes built the pass and its limits (`dp dig U-3UATDDE67HY2ODG7`): the budget, the weights, the ring and the drop stay as they are.
- It lands with the new ground: its diff goes into task/building-plans' branch, never to main by itself.
- What it knows of a house stays in one function beside `map_column_top`: the ground storey's slab inside the walls, the land or landing under the eaves. None of the house plans is settled, so its tests name none.


## Next
Being built on the branch task/hordes-on-facets, from task/building-plans at 56692f89b, which has the ground, the trees and the planned houses (mork-looks-2's word, 2026-12-27). The brief is horde-on-facets.md among the shelf's briefs. After it: a review, the four bench cases on the reference machine, and the diff to mork-looks-2, whose branch it lands with.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
