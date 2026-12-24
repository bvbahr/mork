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
Step 1 is reviewed, mended and checked. The design was reviewed, mended once, checked, and then cut to the table alone. Two high faults and what they touch went with the parts that left, the third with the departure.
Step 2's bench is built, reviewed and mended, and its run on the reference machine held every limit, so P = 2 and K = 6 stand.
The suite with its tests fits its time today (Evidence).
- the branch stays off main until bashing's first version is in, and goes there with task/map-squares below it. Straight walk and bashing's later steps come first and use up some of the room, so the suite's time is measured once more on the merged result
- the harvest is done at the merge

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
Step 1, on 2026-12-24, on the build host under load:
- the three tests of DESIGN.md, point 5, pass (d5061565, 14e2c470). Their new and mended checks each failed once on an injected fault: a stale tail in a reused slot, a wrong chunk size, an ask a tick late, a hand-out that differs for a square nobody keeps, an allocation in `settle`
- one at a time at a load of about 26 they take some 2.2 s, over the 1.2 s estimated: the eight in the sim 1.4 s, the table beside its plain one 0.5 s, the sizes 0.2 s, the reach and the refusal 0.01 s each. The sim test run in turn with its form before the mending, at loads up to 55, was no slower in 6 of 7 pairs
- of the 1722 tests of core, server and content, 1721 passed in one run at a load of 65. `mork-server::world viewer` gave up after 60 s with its view still opening, and passed alone (32.5 s)
- `mise run check` and `dp check` pass
- at 256 actors the table is 131 KB, a slot 12.6 KB and the builder 53 KB
- not shown: the pace, which is step 2's

Step 2's bench, on 2026-12-24, on the build host at a load of 25 to 45, which judges no time:
- each of the six verdicts failed by its own line on a fault of its own: a square left waiting (limit 1, and 3 with it), a slow build (2), a square due a tick late (3), hand-outs left out (4), a tick run long (5), the players' squares given no precedence (6)
- after the review's mending, on the measured set's view, each new check did its work on a fault put in and taken out: a client that stops asking, one told nothing more, one that stops flying and a join a tick late each made the pass none; a square never taken in failed limit 3 and stopped nothing; a skip on the last tick was counted by limit 5 from the server's count alone; a square let go of as it was made failed limit 6
- the flight's rule (ca86494a): with four clients that stop asking and flying a third of the way through the last span the pass was none by the last answer (all four) and the 5 m/s (two of them, 4.7 and 4.8); the chunks sent stayed at their cap, 10128 of 10128. A client that never flies made it none at 0.0 m/s
- the run as committed, five passes of the world test binary on the measured set in 350 s: every pass held every limit; longest done after 41.1, 26.3, 19.4, 18.9 and 25.6 ms, the worker alone 41.1, 26.3, 19.0, 18.1 and 25.3 ms; chunks sent at their cap in each; the eight at 13.4 to 15.1 m/s; other processes 11.7 to 13.4 cores; the corner search 2.1 s
- `scripts/world.sh` itself waited 20 minutes for a quiet host and was stopped before it began
- not shown: a run through `scripts/world.sh`, the corner search's time on four cores
- `mise run check` and `dp check` pass; the server ledger and the 1722 tests of core, server and content passed before ca86494a, which touches only the bench
- the whole flight's speed and the log's last hand-out (ade4df354): a client deaf for most of the flight made the pass none at 2.9 m/s; the last square never taken in failed limit 3 (the poll's tick was the same one that run); nothing taken in gave three verdicts and no panic

**The pace, on the reference machine, 2026-12-24** (`mise run deploy U-RGAS4H5MIQRXOR7W world --ignored --exact square_table::bench` at 75eb082e, with no other process taking CPU; the log is `square-table/step2-rob1.txt` on the shelf). The machine has four cores with eight threads.
- five passes, five measured, every limit held in each
- a square was done at most 16.0 ms after its hand-out, of 200, and took the worker at most 16.0 ms alone, of 67; the 99th of a hundred 11.6 ms once the eight were flying
- 1031 squares a pass, none late and none waited for; a hand-out every second tick while any waited; no tick skipped
- the eight had their squares 68 or 69 ticks after they joined, of 70. That is the pace itself: 32 squares, one every 2 ticks, 6 to be there. So a limit 6 that fails one day says that a tick or a hand-out was left out, and nothing of the worker's speed
- the load was there: chunks at their cap of six a tick, all the answers that the clients could be given, the eight at 13.3 to 15.1 m/s, 248 mobs walking; the server and its clients took some 3.1 cores of CPU
- the worker takes 0.11 to 0.13 of a core meanwhile, and the tick's CPU was 1.73 ms at p99 with the eight in the world

**The suite's time, on the measuring host, 2026-12-24** (`mise run suite-measure 37ba563be`, a run that counted, other processes at 3.1 %): 153 s of 158 with this unit's tests and task/map-squares', where main took 151 s the same day at 435b3d79, which has the code this branch stands on. The bound set before the run was 158 s and at most 7 s over main. One run a side tells a few seconds apart, not two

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
- [ ] perf: accounted. Measured on the reference machine under the server's own load: a square's time, the worker's share of a core, the tick beside it (Evidence). Counted: the askers' work a tick, the slots, the memory. Not measured: the pace beside the new ground's own chunks and far reads, which is run again when the server lives on the table
