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
In: where a horde's zombies come out on a world with `worldgen.faceted`, the tests of it, and four cases of the coming-out bench on the set `new-ground`. Since 2026-12-27 also what the pass may do in a tick there: a cost of its own, and one spot held over ticks while its chunks are built.
Out: how the ground looks, how a body moves on it, and the planned buildings themselves (task/building-plans).

## Context & constraints
- slice/hordes built the pass and its limits (`dp dig U-3UATDDE67HY2ODG7`): the ring and the drop stay as they are, and so does everything on the old ground. Its 64 tries and 500 reads can't hold 0.5 ms on faceted ground, where a warm try costs about 10 µs and is charged 1, and a chunk with a house up to 116 µs and is charged 16.
- It lands with the new ground: its diff goes into task/building-plans' branch, never to main by itself.
- What it knows of a house stays in one function beside `map_column_top`: the ground storey's slab inside the walls, the land or landing under the eaves. None of the house plans is settled, so its tests name none.


## Next
Built, reviewed and timed: task/hordes-on-facets at 3e226a011. mork-looks-2 takes it into task/building-plans, the branch it lands with. When it is in, this unit is harvested and closed.
The far zombies' turns still charge the old weights: B-2CS5FBT3EPCWPOAA, before the new ground comes to main.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 47a2ea737 on the build host: mise run test, 2990 passed, 37 skipped; check and analysis pass. Tests of a flat and a pitched house, a tunnel, 24 drawn places, a fold and return on a slope and a cold square, each seen to fail with its rule taken out.
- A zombie spot costs at most 144 reads: on one axis a body touches two chunks or three plant columns, never both.
- 18ca858d7, after the review's fix round: 2991 passed, 37 skipped, check and analysis pass. astra's verification has nothing left at medium or above; two low findings are B-3P42CESST6RENIXA.
- The reference machine, 18ca858d7, 2026-12-27, others at 0.1 % of its CPU, 2000 ticks a case, p99 of 0.5 ms allowed: facets_most_placed 0.681, facets_steep 0.641, facets_cold_chunks 3.500 (24 chunks with houses in the median tick), facets_mixed 2.300 (its median is 0.958, the tail not explained yet). The seven older cases hold, the dearest at 0.123.
- 3e226a011, with the pass's own cost and the try held over ticks: 3014 passed, 37 skipped at 7733fa940; the commit after it changes only the bench, which was run again with check and analysis. A horde of 60 comes out over a cold town in 14 ticks. astra's review found two medium and one low; all three are settled in its verification.
- The reference machine, 3e226a011, 2026-12-27, two runs, others at 0.0 and 0.1 % of its CPU, 2000 ticks a case, p99 of 0.5 ms allowed: facets_most_placed 0.215 and 0.185, facets_steep 0.198 and 0.176, facets_cold_chunks 0.328 and 0.329, facets_mixed 0.241 and 0.219. The dearest older case is 0.135 and 0.185. The lines: hordes-on-facets-final-rob1.txt among the shelf's briefs.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: on faceted ground a horde comes out on the land under any roof (ChunkStore::land_top), never on the topmost voxel
- [ ] backlog: what a chunk with houses costs to build in the coming-out pass, if the reference machine says it is too dear
- [ ] backlog: the step box reaches 2.6 m down where the drop is at most 1 m, so a spot may ready chunks it never reads (unchecked)
