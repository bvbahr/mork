---
phase: execute
parent: U-3UATDDE67HY2ODG7
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - A new world of a set that names hordes starts with them, the same for the same seed and others for another, each within its area and count; a world that exists already gets none, and the base game has none
  - The table goes through a save and a fresh start whole, with every field that coming out, folding and travelling will need, and each live zombie keeps its horde's number; a save with more than content has room for is refused and says what to raise
  - Content that could pass the table or the sum, or whose distances do not fit the reach, is refused at load by name
---

# task/horde-table

## Purpose
Hordes exist in the world and outlast a restart, before any of them comes out. It is step 1a of the slice's PLAN.md, cut off so that the save's format changes once and is reviewed by itself.

## Scope
In: the table, what content says of hordes and what it refuses, seeds in a new world, saving, the horde's number on each live zombie, the lines in the server's report.
Out: coming out and the demo set (step 1b), folding (step 2), travel (step 3). Their fields are saved from now on.

## Context & constraints
- The slice's DESIGN.md holds the rules: "What a horde is", "Hordes in a new world", "Saving", "The same every time".
- Every distance is stated from the reach the server's content sets (`world.interest`), by the owner's word of 2026-12-25.
- Older saves are refused once this merges (D-D6P6OYIFXHKOTV7Z), the owner's demo world among them. They are told before it merges.

## Next
Everything has passed on d8e73ff48. It is the next merge after task/steady-walkers; the owner is told just before that their demo world starts over.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 39b1e0c7f, 2026-12-26: mork-core and mork-server 1,804 passed, 23 skipped, 4 doc tests; check and analysis green. Review: five findings, all fixed in 6696e1c06 and 39b1e0c7f, verified by a second read (shelf briefs/horde-table-verify-result.md).
- d8e73ff48, on the code of steady-walkers, 2026-12-26: the counted suite run on the measuring host takes 134 s of 158 (governor performance), check and analysis pass.

## Harvest
<!-- Candidates found along the way. -->
- [ ] learning: a rule checked in two places lets its tests guard the copy that never runs
- [ ] learning: a duration saved in ticks needs the tick rate it was counted at beside it
