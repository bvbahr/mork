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
Built, reviewed and in task/building-plans; the design is squares-on-new-ground.md among the shelf's briefs. This unit's cheaper tests are in too (99d0f280a). What is left before the new ground goes to main: a counted run of the suite on the measuring host, on the last state. If it's still over, the dearest left are the steady ticks' allocation test (36 s on the build host), the viewer's (30) and the roof's (18). Then the unit closes with the new ground's merge.

## Evidence
- The table itself: built, reviewed and measured on task/square-table (362e745df, 2026-12-24): 1031 squares a pass, none late, one every 2 ticks and there after 6. Nothing reads from it yet. A departure by the tick alone is on main (d191b587d).
- Whole squares, the reference machine, task/whole-square-price at 808c8b54b, 2026-12-27, others at most 0.1 % of its CPU, one worker, ms at the median and the slowest, of 66.67 (two workers have 133.33): the base game's 20 dearest 5.8 and 10.1; the worst found where houses stand 467 and 494; the worst found where every try fails 583 and 585, of which the list 51 and the roads past the border 41. No chunk was late in any run. squares-price-rob1-whole.txt, -batch.txt and -bench.txt among the shelf's briefs.
- The suite on the measuring host, counted (2026-12-27, 3238ec5ba of task/building-plans, performance, other processes 1.1 %): 177 s of the 158 allowed, all tests pass. The Rust tests take 105 s of it, at six at once. Main's last runs there took about 141 s. The 602 tests the new ground adds take 210 test-seconds on the build host, six of them 89.
- Its dear tests made cheaper (66be84f41, in task/building-plans at 99d0f280a, 2026-12-28): the listed ones take 3.4 s of processor time instead of 11.6, each still seen red with its fault put back. Given up: four mirrored headings of eight, one box in seven asked away from ragged edges, one density of lone buildings, and the hunters' arenas on a map without places. The run counted on the measuring host at 29a12cbd8 was void, as the host was busy.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
