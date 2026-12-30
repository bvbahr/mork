---
phase: finalize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-27
success_criteria:
  - A replay with slow workers gives the same world and the same moves for players, far mobs and hordes, and in builds for tests a square made on the simulation's thread is a panic
  - Eight who join at once and far apart stand on ground within the time a request for a seat lives, on the reference machine under the server's own load, and no square is late
  - 'Nothing in the simulation reads or edits ground in a square that is not there: shown for a body that falls where four squares meet, one that turns back and forth at a border, a far mob after a restart, and a join given up while it waits'
---

# task/squares-in-sim

## Purpose
The server's simulation reads the new ground's squares through the table and never makes one itself, so that no worker's speed gets into the world.

## Scope
In: the design's steps 4 and 5a to 5c (squares-on-new-ground.md among the shelf's briefs)
- 4, the gate: a held seat asks for its squares, and who comes back waits at the gate until they are there; what a new ground refuses at load; the desk while a seat is held
- 5a, start, placement and edits read the table; the spawn's squares are always there; the edits of a save are restored square by square
- 5b, residency: loads carry their slot, and what the table drops is let go of in one call; an edited chunk always takes `load_ticks`
- 5c, the far sim: far mobs and hordes ask the table first, and a far mob's way ends 16 m from where its turn began
Out:
- what clients ask for beyond the table, and the client's own squares (task/squares-for-clients)
- how a square is made and its room (task/square-table); a limit on the building work content may ask for

## Context & constraints
- Nothing in the world may follow from a worker's speed (D-XTTCPLC6TUQITMYH, D-276Z5EFVMZJ73CIW), and nothing is allocated after the start (D-PSG42SGCEEZ762OS).
- Its branch stands on task/square-table at 64d2797bb, whose review holds the slots and locks to be right; that branch's mends are taken in afterwards. It goes into task/building-plans after task/square-table.
- After each step the readers not yet moved go on with the old store (the design's table in section 8).

## Next
-

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 4, 2026-12-27: 2483 tests of core and server, check and analysis pass at 99558f497; each test of the gate failed before its cure. The review found two high and two medium faults, the check closed three; the fourth was a promise about a second join of one player, which the step no longer makes (`briefs/squares-step4-review-astra.md`, `squares-step4-check-astra.md` on the shelf).
- Step 5a (the start, placement and edits read the table), 2026-12-27: 2822 tests of core, server and capi, check and analysis pass at e392325b7. The review found two high and three medium faults. The check closed the three that were fixed; one is 5c's, one is B-TWSXOT5KOSO4GAW2 (`briefs/squares-step5a-review-astra.md` and `squares-step5a-check-astra.md` on the shelf, the second with the lead's ruling on a new finding).
- Step 5b (loads read the table, and a dropped square takes its ground with it), 2026-12-27: 2833 tests of core, server and capi, check and analysis pass at 54600a7fa. The review found nothing to change at medium or above; its two low findings are fixed (`briefs/squares-step5b-review-astra.md` on the shelf, with the lead's ruling). In a place built up all over, a player waits 7 ticks for the ground they step on (5 before), eight at once 36 to 38 (34 to 36). Giving up a square's ground takes at most 75 µs on deb15.
- Step 5c (far mobs and hordes read the table, and the sim has no old store), 2026-12-27: 2859 tests of core, server and capi, check and analysis pass at 3e33d041d. A prompt and a slow worker leave the same far world. The review found one high, one medium and one low fault, all closed by the check (`briefs/squares-step5c-review-astra.md`, `squares-step5c-verify-astra.md` on the shelf): among them, the start now refuses a kind that can't walk on facets. On rob1 the work of `far_turns::bench` is line for line as before at 09a2ad38a and every price covers its cost; a square found missing costs 0.10 µs (2.06 before); `siege_ground::bench` p99 4.55 ms of 8.
- The whole branch, 2026-12-27: the gate passes at 85b84d332 with task/building-plans at 435599294 merged in, 3295 tests on the suite's own view (128 m by 48 m). Six tests of the server had failed there first: they put players, trees or a mob by hand on squares that only the longer view's start makes. The server was right in all six, the tests now make the squares they stand on, and each still fails with its fault put back on both views.
- Criterion by criterion. 1: server/src/sim/worker_speeds.rs runs players and far mobs with prompt and slow makers, step 5c's herds with it, and `sim_thread::check_maker` panics where a square is made on the sim's thread. 2: task/squares-for-clients' run on the reference machine at ecce57594: eight at once beside 256 bodies, the last let in 67 ticks after all asked, of 70, and no square of 32 late in five passes. 3: a fall where four squares meet (worker_speeds.rs), a join given up while it waits (map_squares.rs), a restart and a border in the tests of 5a to 5c.
- On main since d8aeb9d69 (2026-12-30), with the new ground. Its code is that of 507250ae8, where CI, the suite on deb19 and the whole load scenario pass (slice/faceted-ground, Evidence).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: settled by step 5b, which gives up a square's chunks with the square. It was: ChunkStore::sliver_block (task/rock-ground) reads the map square when a hunter strikes a sliver whose owner is gone, and counts on the square of a held chunk being ready. Once squares can leave the table, it answers None there and the hunter finds nothing to strike: keep the square as long as its chunks are held, or test that case.
- [x] backlog: recorded as B-Q2NVPTUBRWFJIX64. It was: a second join of one player may run out of patience: someone else takes the free slot while its squares are missing, and it then waits for a slot twice (108 ticks where the start allows 100). A host at half its rate isn't covered either. It takes 4 x players x P + K ticks and twice the slot's wait, or a slot kept for whoever waits for squares
- [x] decision: on main since d8aeb9d69: D-G7T6KRHCL4YTRXLC gets the new ground's part: a seat is held for whoever waits for squares or for a slot held back, and the desk gets a slot while more are free than seats are held; on the old ground any held seat refuses it
