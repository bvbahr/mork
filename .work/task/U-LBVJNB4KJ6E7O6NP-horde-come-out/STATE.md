---
phase: finalize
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
Closed with the owner's answers of 2026-12-26.

## Evidence
- Cost on the reference machine at c69d36860 (2026-12-26, 2,000 ticks a case), 99th percentile: 0.006 ms with 64 hordes and nobody near (0.1 allowed); on ticks it tries 0.124 ms on cold ground, 0.100 with every spot blocked, 0.087 with every try refused before its first read (0.5 allowed).
- Of 1,000 spots on the base game's open land 6 are refused: 2 under an overhang, 4 over a cave's mouth.
- Its one round of fixes (0c3a33958 to e63331aee, 2026-12-26): the turn between hordes goes into the save (format 5), the wide search's end and the tick's stage are guarded, one place says where the open land's surface is, and the demo's start, its way and its first horde stand on laid ground. Verified: merge, nothing of medium weight or above. Here 2,511 of 2,511 tests at 5570bdf88; check and analysis again with main merged in.
- On a server of demo-hordes a client that only holds forward walks 211 m from the start without a stop and has the horde standing 40 m ahead of it; some metres on, the first zombies hunt it (pictures looked at).
- Counted run at 1da6a2673 (main merged in) on the measuring host, 2026-12-26: green, 138 s of the 158 allowed, other processes 3.0 % of the CPU (7 allowed).
- The owner, 2026-12-26 (sheet drive-calls/2026-12-26-open-questions on the shelf, horde-in-plain-sight = no): met the horde, and how zombies come into view and go out of it does not bother, with the usual view or the long one. It stays as it is. The last criterion holds.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: 0.006 of 0.1 ms with nobody near, at most 0.124 of 0.5 on ticks it tries, on the reference machine; no gap left on this ground, and the new ground's cost is task/hordes-on-facets'
