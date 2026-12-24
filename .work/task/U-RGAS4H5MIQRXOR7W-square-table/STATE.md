---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - A square of the map handed out at one tick is there a fixed number of ticks later whatever the worker's speed, and which one is handed out next follows from the sim alone, both shown beside a plain second table and with slow workers
  - On the reference machine, under the server's own load and with eight who join at once far apart, squares go out at the pace while any wait, and none is late
  - Every table, queue and scratch is sized at load from declared capacities, and content or capacities that do not fit are refused by name
  - Its tests fit in the suite's time on the measuring host beside what else is waiting to land
---

# task/square-table

## Purpose
The generator rests on squares of the map that take milliseconds to work out. If one came whenever a worker was done, the worker's speed would leak into the world. So they need a table that says at which tick each is there. This unit builds that table and shows on a real server that its pace holds, before anything reads from it.

## Scope
In:
- the server's table of squares, its queue and its worker, by "When a square is not ready" of slice/faceted-ground's DESIGN-map.md
- who asks and lets go: players and mobs in the world
- the piece shared with the chunks' load slots, and the map as plain data
- the pace shown on a real server that eight join
Out:
- whatever reads a square or waits for one: chunks, far reads, edits, seats, the client. These parts left the unit on 2026-12-24 after the check of its design. PLAN.md has their order, criteria and open faults, CARRIED.md what was designed for them
- the rules of the map (task/map-squares, on whose branch this stands), which the owner's answers on the walk may still change
- what a chunk of the new ground holds, and how a body, a ray or a dig reads it
- buildings, caves, light in tunnels, the look of roads

## Context & constraints
- It is the first part of slice/faceted-ground's PLAN.md, point 3, and is taken first because nothing the owner is asked about the map changes it.
- It stays off main with the rest of the new ground until the first version of bashing is in (the owner, 2026-12-23, sheet rough-ground).
- The pace is a square every 2 ticks, there after 6, one worker making squares and nothing else. It is a target, measured with nothing else on the server.
- The horde's lead changes the server's tick and the residency's neighbours on main meanwhile (milestone/horde). This unit adds two calls to the tick and moves nothing.

## Next
Step 1 is built and not yet reviewed. The design was reviewed, mended once, checked, and then cut to the table alone. Two high faults and what they touch went with the parts that left, the third with the departure.
- step 1 is reviewed
- the lead copies "The parts that left" of PLAN.md to the slice's plan, and opens the departure as a unit of its own
- the lead mends DESIGN-map.md by the three corrections that DESIGN.md lists under "Now"
- before step 2: a scene with a map and 248 mobs, a load of eight clients, and a way to read the squares out of the recorded ticks

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Step 1, on 2026-12-24, on the build host under load:
- the three tests of DESIGN.md, point 5, pass, and each failed on the fault it is there for. They take some 2.2 s one at a time, over the 1.2 s estimated, most of it the eight in the sim
- the 1722 tests of core, server and content pass, with `mise run check` and `dp check`
- at 256 actors the table is 131 KB, a slot 12.6 KB and the builder 53 KB
- not shown: the pace, which is step 2's

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: who asks for a square is settled once a tick in three passes, and a square that is being built keeps its slot until it is due
- [ ] backlog: six chunks a tick do not feed two players who drive at 20 m/s, nor eight who run far apart, in a model that counts ticks; milestone/vehicles needs another number or another way
- [ ] process: a design that covers a mechanism and all its readers was too large to review sound; the part that can prove the whole wrong goes first and alone
- [ ] perf: designed only. Counted: the askers' work a tick, the slots, the waits. Not measured: anything in the engine. The gap is the pace of the squares under the server's own load, which step 2's run measures
