---
phase: execute
parent: U-3UATDDE67HY2ODG7
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - A player who walks to where a horde stands in the table finds its zombies standing there, and none was placed within the distance at which any client is told of others (world.interest), by a test at every placement
  - Folded and live members add up on every tick, across a save and a fresh start, and the same seed and inputs give the same zombies, places and ticks
  - On the reference machine the pass takes at most 0.1 ms at the 99th percentile with 64 hordes and nobody near, and at most 0.5 ms on ticks it tries, in each of the design's three cases
  - The owner has met a horde on a demo server of the set demo-hordes
---

# task/horde-come-out

## Purpose
A horde stands in the server's table and nobody can meet it. With this step a player who walks over open land finds one there, already standing: the first thing of slice/hordes there is to see.

## Scope
In: the slice's PLAN, step 1b: the rule by which members come out, the wait and the widening search, their report and their cost, and the demo set `demo-hordes` with its words in README.
Out: folding back in (step 2), hordes that walk (step 3), fading in at the edge of what a client is told, which waits on what the owner sees in the demo.

## Context & constraints
- The slice's DESIGN.md is what the owner approved: "Coming out", "The same every time", "The tick", "Tests".
- Starts from task/horde-table (U-TCRCVR6GRVWY3DEU): the table, the seeds, the save's fields for the wait and the search.
- The check of the ground under a body is the far mobs' own, shared, so that slice/faceted-ground finds one place to change.
- The pass runs every tick on the simulation's thread and allocates nothing (D-PSG42SGCEEZ762OS).

## Next
Built (c69d36860), reviewed, and in its one round of fixes (horde-come-out-fixes.md among the shelf's briefs): the way to the demo's first horde cannot be walked, the turn between hordes is not saved, and one test does not reach what it guards. Then one verification of the fixes, main merged in (what main has of this branch ends at 301034046), the gate, the merge, and the demo for the owner.

## Evidence
- Cost on the reference machine at c69d36860 (2026-12-26, 2,000 ticks a case), 99th percentile: 0.006 ms with 64 hordes and nobody near (0.1 allowed); on ticks it tries 0.124 ms on cold ground, 0.100 with every spot blocked, 0.087 with every try refused before its first read (0.5 allowed).
- Of 1,000 spots on the base game's open land 6 are refused: 2 under an overhang, 4 over a cave's mouth.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
