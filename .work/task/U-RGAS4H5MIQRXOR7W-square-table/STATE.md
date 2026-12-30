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
The generator rests on squares of the map that take milliseconds to work out. If one came whenever a worker was done, the worker's speed would leak into the world. So they need a table that says at which tick each is there. This unit builds that table and shows on a real server that its pace holds, before anything reads from it.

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
- The horde's lead changes the server's tick and the residency's neighbours on main meanwhile (milestone/horde). This unit adds two calls to the tick and moves nothing.

## Next
Built, reviewed, mended, checked and in task/building-plans, with a bench beside it in which one player asks for its own ground anew (task/own-asker, measured on 2026-12-28, see Evidence).
The suite has the room it needs before main (Evidence, 2026-12-29); task/mesh-test-time makes the tests of the mesh, the ground and the cone cheaper still. What is left to look at if it is ever short again: beside `viewer` only one place of six is used for the first 12 s, the hunt's allocation test waits on ticks for 27 s, the window steps take some 32 s in a row.
Whatever is made cheaper is seen red with its fault put back (L-47SSAV2HZOWR7GQS); the limit stays (D-4DCUEZRCVRYPM5K4). The allowance that was kept for this is B-OYF7E2E7LV7L2ODN.
It goes to main with the rest of the new ground, after a counted run of its last state, and closes then; its harvest is settled.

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

Step 3, on 2026-12-27, a square with its houses, whole and in the table, at b393467ea:
- 2492 tests of core and server (40 s on the build host), `check` and `analysis` pass at 6677b6512, the merge with the rock, the hunters and the doors
- the room is 4 slots for each actor and 3 more, of 58 808 B: 62.3 MB at 264 actors, 3.9 MB at 16
- the widest lone plan with its overhang and approaches is 22 voxels of 96 allowed, and a plan that may pass 96 is refused by name at the load
- the review found one medium and three low faults, and the check of their mending closed all four with nothing new (`briefs/square-table-review-astra.md`, `square-table-check-astra.md` on the shelf)

**The suite's time with the whole new ground, on the measuring host, 2026-12-28** (`mise run suite-measure a541c7d10`, a run that counted, other processes at 0.2 %): 177 s of 158, all 3,350 tests pass. The tests add up to 500 s, 83 s over six places, and run for 104 s: one test of the plants (26 s) starts among the last and runs alone for 15 s. It is made cheaper with step 5 of task/client-squares; the limit stays (D-4DCUEZRCVRYPM5K4)

**Counted again without the old store of squares, 2026-12-28** (`mise run suite-measure 1e7e17dca`, a run that counted, other processes at 0.0 %): 159 s of 158, all 3,358 tests pass. The Rust tests take 87 s where they took 104, and add up to 463 s, 77 s over six places; the last test to run alone is gone. A run ten minutes earlier took 184 s and was void, with other processes at 22.6 %.
- **One of eight asks for its own ground anew as fast as its stream takes it, on the reference machine, 2026-12-28** (`square_table::bench` with `MORK_SQUARE_ASKER=own` beside `base` at a4c696ebd, two runs a side in the order own, base, base, own; the rules stood on the shelf before the runs, `briefs/squares-for-clients.md`): every rule holds. While the eight join, the tick's p99 is 3.05 ms with the asker and 3.12 with an eighth ordinary player in its place (`base`); afterwards 3.08 and 3.14. The other seven wait 269.35 ms at p99 against 269.05, and 272.45 against 272.85 afterwards. No square and no load was late, none was refused.
- **The steps that open no window run at once, on the build host, 2026-12-28** (f168d8443, and 081e53f36 after the review): the suite in the gate takes 133 and 129 s of 158, where it took 151 before. The eight steps take 7 s together. A run ended midway leaves no process behind. The review found one medium and one low fault: a port that a second server needs again could go to another test in between, and the runner's test missed a split or joined argument. Both are mended, each planted argument fault was seen red, and the check of the mending found nothing new (`briefs/suite-steps-result.md` on the shelf). It isn't a counted run.
- Whole squares, the reference machine, task/whole-square-price at 808c8b54b, 2026-12-27, others at most 0.1 % of its CPU, one worker, ms at the median and the slowest, of 66.67 (two workers have 133.33): the base game's 20 dearest 5.8 and 10.1; the worst found where houses stand 467 and 494; the worst found where every try fails 583 and 585, of which the list 51 and the roads past the border 41. No chunk was late in any run. squares-price-rob1-whole.txt, -batch.txt and -bench.txt among the shelf's briefs.
- The suite on the measuring host, counted (2026-12-27, 3238ec5ba of task/building-plans, performance, other processes 1.1 %): 177 s of the 158 allowed, all tests pass. The Rust tests take 105 s of it, at six at once. Main's last runs there took about 141 s. The 602 tests the new ground adds take 210 test-seconds on the build host, six of them 89.
- Its dear tests made cheaper (66be84f41, in task/building-plans at 99d0f280a, 2026-12-28): the listed ones take 3.4 s of processor time instead of 11.6, each still seen red with its fault put back. Given up: four mirrored headings of eight, one box in seven asked away from ragged edges, one density of lone buildings, and the hunters' arenas on a map without places. The run counted on the measuring host at 29a12cbd8 was void, as the host was busy.
- CI's check (task/check-room, in task/building-plans since 93322afb4, 2026-12-28): its steps run at once, 39 and 50 s of 60 on the runner where they took 79; CI run 52383772774 passes whole, 3,428 tests and the drawn scenarios among it, its suite 173 s there (the limit of 158 is the measuring host's).
- Counted at 4f51cb341 on 2026-12-29 on deb19, the owner's choice for measuring that day (4 cores; other processes 3.1 %, performance; 3,611 tests, all pass): 163 s of 158. Rust tests 108 s, window steps 32 s in a row (ui 21, without assets 7, play 4). For the first 12 s only two tests run, as `viewer` holds five places of six. The run of main (b111a5479) beside it was void, other processes used 42 %.
- Main (b111a5479) counted on deb19 on 2026-12-29, third try: 150 s of 158 (other processes 2.6 %, 2,610 tests; Rust tests 74 s). The new ground's 163 s come from 1,001 more tests, 173 s of test time over six places, none of them over 7.1 s, and 23 s that tests of both take longer. More places beside `viewer` would give some 4 s, so most of the 15 s wanted has to come from cheaper tests. With plan-limits in (2521e7e55): 3,624 tests and every client and window step pass, 164 s of 158 (other processes 2.6 %).
- Room made (task/suite-room, 2026-12-29), counted on deb19, performance: 158 s of 158 at ac4f4e1fd, with capi's library tests on one load of the content a process (53.3 to 32.9 s together) and the buildings' check 2.5 times as fast (17.7 to 6.9 ms for the base plans; core's library tests 151.7 to 136.5 s together); 146 s at 3d966737f, with the server's scenario binaries two at a time beside the rest, as they mostly wait on ticks (Rust tests 103 to 91 s); 145 s at the last commit, 365ac42c9 (3,629 tests, other processes 2.5 %). No test was taken out and none checks less. New tests hold the check to its rule cell by cell, and the order of its refusals; each was seen red with a planted fault. The review found one low fault and two nits, all mended (`briefs/suite-room-review-astra.md` on the shelf).
- task/mesh-test-time (mork-looks-2), merged at 4a7e71e73: the mesh, ground and cone tests of core take 50.9 and 51.2 test-seconds, from 74.6 and 80.7 (deb19, two rounds by turns, 229 tests, at 09d65b111). No test is gone and no bound changed. 24 faults were planted, of which 17 also ran against the old tests and turned the same ones red; three were caught by nothing, before or after, and are a backlog item. Gate at 066e77e8c: 3,630 tests. The whole suite isn't counted on deb19 with it yet.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: who asks for a square is settled once a tick in three passes, and a square that is being built keeps its slot until it is due → added to D-XTTCPLC6TUQITMYH, which holds when a square is there
- [x] backlog: six chunks a tick do not feed two players who drive at 20 m/s, nor eight who run far apart, in a model that counts ticks; milestone/vehicles needs another number or another way → recorded as B-F27HC5JG6DPSTJXI
- [x] process: a design that covers a mechanism and all its readers was too large to review sound; the part that can prove the whole wrong goes first and alone → recorded as L-UWIILESMNKLZP2UT
- [x] perf: accounted. Measured on the reference machine under the server's own load: a square's time, the worker's share of a core, the tick beside it (Evidence). Counted: the askers' work a tick, the slots, the memory. Not measured: the pace beside the new ground's own chunks and far reads, which is run again when the server lives on the table → no record: the pace beside the new ground's own chunks was run since, at a4c696ebd on 2026-12-28 with 248 mobs walking, and every rule held (Evidence)
- [x] learning: cbindgen exports an associated constant of a private type and the header check fails on it; a `const fn` keeps it out → dropped: L-MS3EOJMN54ODM2ZS and L-MYS4LCW67CK4WUHI hold it
