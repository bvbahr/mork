---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - A square of the map handed out at one tick, with its roads past the border and its buildings, is in the server's table a fixed number of ticks later, on the reference machine and for the base game's dearest squares with room to spare
  - Every table, queue and scratch is sized at load from declared capacities, and content or capacities that do not fit are refused by name
  - No house of the base game changes, shown over the 256 squares used for the last merges
  - Its tests fit in the suite's time on the measuring host beside what else is waiting to land
---

# task/square-table

## Purpose
The generator rests on squares of the map that take milliseconds to work out. If one came whenever a worker was done, the worker's speed would leak into the world. So they need a table that says at which tick each is there, before any ground is made from them.

## Scope
In:
- the server's table of squares, its queue and its workers, by "When a square is not ready" of slice/faceted-ground's DESIGN-map.md
- the whole square in it: list, roads past the border, buildings and their outside doors, in room of a fixed size
- the pace for a whole square of the base game, and a test that notices when its content gets dearer
Out:
- a limit on the building work that other content may ask for (in the backlog)
- the simulation's reads, the gate and the start (task/squares-in-sim, U-NPJVA34TUXQMYMPW)
- what clients ask for, and the client's own squares (task/squares-for-clients, U-WQCW2YOYREI24PSG)
- the rules of the map (task/map-squares, on whose branch this stands)
- what a chunk of the new ground holds, and how a body, a ray or a dig reads it

## Context & constraints
- It is the first part of slice/faceted-ground's PLAN.md, point 3, and is taken first because nothing the owner is asked about the map changes it.
- It stays off main with the rest of the new ground until the first version of bashing is in (the owner, 2026-12-23, sheet rough-ground).
- The pace is a square every 2 ticks, there after 6, one worker making squares and nothing else. It is a target, measured with nothing else on the server.
- The horde's lead changes the server's tick, the far tier and the joins' neighbours on main meanwhile (milestone/horde). What this unit needs changed there is shown to them before it is built.

## Next
Narrowed on 2026-12-27 to the first of three pieces. The design for all three is squares-on-new-ground.md among the shelf's briefs, reviewed twice; this unit is its steps 1 to 3.
1. The whole square's price: measured (Evidence). It took down the design's rule for content at load, which would have refused the base game. The allowance meant to take its place had two high findings open after its verification, so it left this unit for the backlog.
2. The merge of task/building-plans into task/square-table, once the roof's first step is in there (mork-looks-2 says when).
3. Fixed room, the check of lone plans' size and the guard for the base game; then back into task/building-plans, with step 1's bench (task/whole-square-price, 808c8b54b).

## Evidence
- The table itself: built, reviewed and measured on task/square-table (362e745df, 2026-12-24): 1031 squares a pass, none late, one every 2 ticks and there after 6. Nothing reads from it yet. A departure by the tick alone is on main (d191b587d).
- Whole squares, the reference machine, task/whole-square-price at 808c8b54b, 2026-12-27, others at most 0.1 % of its CPU, one worker, ms at the median and the slowest, of 66.67 (two workers have 133.33): the base game's 20 dearest 5.8 and 10.1; the worst found where houses stand 467 and 494; the worst found where every try fails 583 and 585, of which the list 51 and the roads past the border 41. No chunk was late in any run. squares-price-rob1-whole.txt, -batch.txt and -bench.txt among the shelf's briefs.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
