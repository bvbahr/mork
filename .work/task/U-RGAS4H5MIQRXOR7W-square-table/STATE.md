---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - A square of the map handed out at one tick is there a fixed number of ticks later for the sim and the far mobs alike, and a replay with slow workers gives the same world and the same moves; a client whose square is late only shows it late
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
The design was reviewed and mended once (DESIGN.md, PLAN.md). One check of the mends follows and ends the review. Then:
- the lead mends DESIGN-map.md by the list in DESIGN.md, "Where DESIGN-map.md has to change"
- the horde's lead sees what PLAN.md's steps 2, 4 and 5 change in their code
- step 1 is briefed

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the seed's ground is read only through a square the table hands out, and a join that waits for squares holds its seat and its character
- [ ] decision: a departure follows from the tick alone, and only the lane's buffers wait for the threads
- [ ] backlog: six chunks a tick do not feed two players who drive at 20 m/s, nor eight who run far apart, in a model that counts ticks; milestone/vehicles needs another number or another way
- [ ] perf: designed only. Counted: the askers' work a tick, the slots, the waits. Not measured: anything in the engine. The gap is the pace of the squares under the server's own load, which step 6's run measures
