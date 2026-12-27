---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - A square of the map handed out at one tick is there a fixed number of ticks later for the server, the client's prediction and the far mobs alike, and a replay with slow workers gives the same world and the same moves
  - Eight who join at once and far apart stand on ground within the time a request for a seat lives, on the reference machine under the server's own load, and no square is late
  - 'Nothing reads or edits ground in a square that is not there: shown for a body that falls where four squares meet, one that turns back and forth at a border, a far mob after a restart, and a join given up while it waits'
  - Every table, queue and scratch is sized at load from declared capacities, and content or capacities that do not fit are refused by name
  - Its tests fit in the suite's time on the measuring host beside what else is waiting to land
---

# task/square-table

## Purpose
The generator rests on squares of the map that take milliseconds to work out. If one came whenever a worker was done, the worker's speed would leak into the world. So they need a table that says at which tick each is there, before any ground is made from them.

## Scope
In:
- the server's table of squares, its queue and its worker, by "When a square is not ready" of slice/faceted-ground's DESIGN-map.md
- who asks and lets go: players, mobs, those who join, respawn or are moved
- what waits for a square: chunks, far reads, edits, seats
- the client's own squares, for its chunks and its prediction
- the pace shown again on a real server that eight join
Out:
- the rules of the map (task/map-squares, on whose branch this stands), which the owner's answers on the walk may still change
- what a chunk of the new ground holds, and how a body, a ray or a dig reads it
- buildings, caves, light in tunnels, the look of roads

## Context & constraints
- It is the first part of slice/faceted-ground's PLAN.md, point 3, and is taken first because nothing the owner is asked about the map changes it.
- It stays off main with the rest of the new ground until the first version of bashing is in (the owner, 2026-12-23, sheet rough-ground).
- The pace is a square every 2 ticks, there after 6, one worker making squares and nothing else. It is a target, measured with nothing else on the server.
- The horde's lead changes the server's tick, the far tier and the joins' neighbours on main meanwhile (milestone/horde). What this unit needs changed there is shown to them before it is built.

## Next
The table itself is built, reviewed and measured on task/square-table (362e745df, 2026-12-24), whose own STATE.md has the evidence: on the reference machine 1031 squares a pass, none late, a square every 2 ticks and there after 6. Nothing reads from it. The first of the parts that left it, a departure by the tick alone, is on main (d191b587d).

What is left is that the new ground reads its squares through it, on the server, for the far mobs and on the client. `MapSquares` (core/src/world/ground.rs, on the new ground's branch) keeps its built, asked-for and building squares in maps and a queue that start empty and grow as long as the world runs, and some callers build on the simulation's thread. D-PSG42SGCEEZ762OS wants them sized at load. The parts were designed before the new ground and had two high faults open, so a planner designs them anew (2026-12-27; squares-on-new-ground-design.md among the shelf's briefs), then a review, then code.

Since 22ad06a8d on task/new-ground a built square also holds `Past` (core/src/world/map/past.rs): the roads that shape the first node past its border without touching it. Two things follow for the design: its list is made to measure on the heap, of at most four times `MAX_NEAR_LINKS` roads, and needs its place in the sized table; and its work lies outside the map's pinned counts (0.02 to 0.05 ms a square, about 2 ms more for 43 of 6,400), so the pace is shown with it, in the worst case and not on the mean.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
