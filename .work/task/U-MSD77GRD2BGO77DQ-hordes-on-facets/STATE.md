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
Built on task/hordes-on-facets (408e22e44, from 56692f89b of task/building-plans); astra found nothing wrong in the production code, but one high and three medium findings in the tests and benches (hordes-on-facets-review-result.md among the shelf's briefs): the fix round runs, then one verification of the fixes. Then the four faceted cases of the coming-out bench on the reference machine, once the ten-part scenario is off it: facets_cold_chunks is the one at risk. If it misses 0.5 ms the limit stays, and the pass gets cheaper. Then the diff goes to mork-looks-2, whose branch it lands with; the brief is horde-on-facets.md among the shelf's briefs.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 47a2ea737 on the build host: mise run test, 2990 passed, 37 skipped; check and analysis pass. Tests of a flat and a pitched house, a tunnel, 24 drawn places, a fold and return on a slope and a cold square, each seen to fail with its rule taken out.
- A zombie spot costs at most 144 reads, as the brief says: on one axis a body touches two chunks or three plant columns, never both. The 164 of 408e22e44 adds two maxima that never meet; it is put right in the fix round.
- Not measured on the reference machine yet. On the loaded build host, 99th percentile: facets_most_placed 0.44 ms, facets_steep 0.38, facets_mixed 0.75, facets_cold_chunks 1.79.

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
