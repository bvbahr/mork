---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-07
success_criteria:
  - The shipped view reaches 128 m horizontally and 48 m vertically each way, with slots and mesh pages derived from the view, not stated beside it
  - Far terrain is drawn from coarse meshes without cracks against near terrain, shown in shots from the views the scenario suite flies
  - The far view holds terrain's GPU and CPU budget on rob1 in the views the scenario suite flies, measured with the stamped instruments
  - A view walking a straight line still holds its footprint with no allocation after freeze, and no main-thread system passes 3 ms while chunks arrive
---

# slice/fit

## Purpose
Slice 7 of shared-world's PLAN.md: the far view fits rob1. The view reaches 128 m horizontally and 48 m vertically (D-CBCY4M2MH23FPM7A) inside terrain's budget, through coarse far meshes, occlusion culling (B-32BZUWP7VQ3M5PNZ) and slots and mesh pages derived from the view (B-WJXZDGOVFF6R4WDU).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Close: merged to main as 210b31e with task/input-stream-tidy; harvest done.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- In progress, rob1 frame-unsynced gpu-terrain p50/p99 against 7 ms: full detail at 039b71f 6.75/19.9 ms (12390 pages, load 6.75, disturbed); strip at ab28b1d 5.8/14.0 ms (load 2.2); coarse at 7855c60 4.6/5.9 ms (4535 pages, load 12-13, disturbed, to be repeated on a quiet rob1), pump p99 2.2 ms, frame CPU p99 2.4 ms; logs and shots under /opt/coding/share/mork/fit/
- Branch slice/fit at 12a2917: suite 89 s of 120 s, check 11 s; view 128x48 m holds 14157 chunks and 1225 columns, mesh pages per level [72, 21, 13] from content, session block 98 MB (139 before), client 218 MB resident, GPU mesh pages about 21 MB
- rob1 frame run at 12a2917 (load 0.86): connect-to-playable 3.08 s of 5 s (15.8 s before), near view 1.27 s, pump p99/max 1.6/2.7 ms of 3, frame CPU p99 3.8 ms of 8, GPU total p99 10.0 ms of 14, terrain GPU p99 9.0 ms OVER its 7 ms in the cave view (8.4 ms in a second run); terrain time follows pages drawn at about 1.3 us a page
- rob1 world run (load 0.56): 15 of 15 pass; straight walk pump p99/max 0.74/1.2 ms, view centre set in 0.54 ms at most, peak send 3.8 Mbit/s of 8; 8 walking players tick p99 0.53 ms of 8 and 76 kbit/s of 256 to the busiest; 0 allocations in 1724 pumps (local); server block 62 MB for 8 players (32 before)
- Shots near, far, horizon, cave at the tip and for coarse levels from 32/64 m against 48/96 m under /opt/coding/share/mork/fit/; with 32/64 m the cave view's terrain max is 6.9 ms and the session block 92 MB, coarse blocks show on hills about 40 m away
- Review (Fable) at 12a2917: seams watertight, figures match the logs; two must-fixes (terrain GPU 8.4-9.0 ms of 7 in the cave view is the steady state there; pump max 3093 us after the per-pump limits were raised fourfold) and six should-fixes; /opt/coding/share/mork/fit/review-findings.md
- Review fixes, slice/fit at fa00297 (12 commits on 12a2917): suite 96 s of 120 s, check 6 s; all 12 findings addressed (the allocation test's growth not explained, it now measures after a warm-up)
- rob1 at fa00297: terrain GPU p99 5.0 ms of 7 in every view (8.3-9.0 before) from a page face mask, no occlusion culling needed; pump p99/max 1.26/2.88 ms synced and 0.86/2.81 unsynced of 3; connect-to-playable 3.18 s of 5; server block 34.3 MB for 8 players (62.0); client session block 112 MB (98); eight simultaneous joins tick p99 5.4 ms of 8 (wall time with eight in-process clients, 0.8-15 ms locally, asserted only as no missed ticks); walk test's worst pump 3.24 ms with another lane's client running; shots at fa00297 match 12a2917
- Main (dig and identity) merged into slice/fit as 313d5e8: API 14, protocol 10; suite 92 s of 120 s at load 15-17, check 11 s; a new replica test proves an edit remeshes at its chunk's level (a level-boundary chunk and a level-2 air cell) with page face masks right; server block 34.37 MB, client session block 113.5 MB
- rob1 at 313d5e8, ALL on the performance governor (budgets are judged on powersave): synced frame run terrain GPU p99 5.6 ms of 7 (fa00297 re-run the same day reads 5.5, so the 0.5 ms over the earlier 5.0 is the machine's day), pump p99/max 1.05/1.36 ms, frame CPU p99 2.06 ms, connect-to-playable 3.29 s, first frame 4.20 s; dig run 11 breaks and 3 placings applied; world 21 of 21, walk's worst pump 0.98 ms (the earlier 3.24 ms came with another lane's run), eight simultaneous joins tick p99 8.06-8.09 ms against 8 with 0 missed; shots at 313d5e8 show no holes; logs rob1-*-313d5e8-* under /opt/coding/share/mork/fit/
- slice/fit at ec843fd (main merged as 259d270, input-stream included; API 14, protocol 11): eight simultaneous joins on powersave read 7.1-18 ms of 8, from about 2,500 answer dispatches in one tick after answers_in_flight went 32 to 256; d769ace capped 128 a client (lone join slowed to 4.57 s), ec843fd shares world.answers_per_tick (512) among seated clients in the tick's rotating order, with a unit test. rob1 powersave at ec843fd: pump p99/max frame 1.30/2.28, unsynced 0.95/2.30, walk 0.19/1.16 ms of 3; eight joins worst tick 1.4-3.5 ms alone (one 9.7 at load 2.9), 4.7 ms in the world run, of 8; terrain GPU p99 5.5/4.8/5.2 ms of 7; GPU total p99 6.8 of 14; frame CPU p99 3.6 of 8; connect-to-playable 3.10-3.24 s of 5; server tick p99 0.72 ms; world 22 of 22; eight walkers tick p99 0.45 ms, 76 kbit/s; server block 34.37 MB, client session block 113.5 MB. Shots near, far, horizon, cave at the tip: /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/fit/fit.ask.json. CI dispatch 47924018236: windows passes, linux fails only the edit-cost test that fails on main too (task/green-ci); terrain::an_edit_is_drawn_within_a_few_frames_of_its_arrival flaked twice, passed on rerun. PR #2 was opened before the no-PR rule and closed.
- Fable review of 12a2917..ec843fd (2026-12-07): merge after fixes, no must-fixes; both merges keep both sides. Should-fixes sent back: share the answer budget among seats that ask, not seated ones (a join to seven idle seated players averages about 174 a tick); bound answers_per_tick below by capacity.players; pin the sharing in the unit test; a dropped serve loses a lent buffer (inherited from main, allocation after freeze); stacked doc comment, allocation test reads cumulative builds.
- Owner on /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/fit/fit.ask.json (2026-12-07): the far terrain reads right in the near, far, horizon and cave shots (criterion 2 judged good: merge it); world.answers_per_tick stays 512.
- Review fixes at 72892aa (8eae9dd fixes, 80106a8 a world test of one join among seven idle, 72892aa main merged with green-ci): answers shared in two passes (equal parts per seated client, then the remainder in the tick's order to those with more to ask); budget bounded capacity.players..=MAX_QUEUE_DEPTH, let-go wants applied whatever is left; unit test pins total, use and per-asker floor across lone, partly seated and idle cases; deliver returns a lent buffer through a drop guard, proven by a hostile allocation test that fails without it (generation threads allocate 9 times); allocation test counts builds from before the measured spans (it had measured none: clients now ask for the chunks they build in). CI 47935446444 green, linux and windows, 367 of 367. rob1 powersave: lone join connect-to-playable 3.16 s (others 11.3) and 3.34 s (47.6) of 5; pump p99 1.44 ms, max 3.05 ms (one frame) of 3; eight joins tick p99 2.5 ms of 8, all drawn 1.34 s after (others 63.3, world run 1, 23 of 23); join among seven idle 5.26 s against 5.27 s for a lone join of that view. Disturbed by another project's load (others 155-400): connect 4.51 s, one world run aborted on the eight builders' tick at p99 8.2 ms, eight joins up to 10.3 ms at load 4-5. Logs: $MORK_BUILD/db4833954864/deploy/fit-U-333QZIPE2XNELDGU-80106a8ebe/. A Fable re-check of the fixes is running.
- Owner (2026-12-07): merge as is; the pump's one 3.05 ms frame goes to backlog (B-MR7P4MBYNIWF7MO2).
- Fable re-check of 8eae9dd..72892aa (2026-12-07): merge after fixes. Must-fix: take_all_asks' second pass (server/src/sim.rs ~585-596) passes a client's unused second share only to clients after it, so started_per_tick(20, [8, 40, 0]) at tick 1 starts 18 while seat 1 still wants 30, and a client out of answer slots strands its share too; repeat the pass until nothing is left or no one wants, add [8, 40, 0] and a slot-limited case. Should-fix: content.rs:495-499 says a lone client is bounded by its slots, not the budget, against the test; 'part' and 'share' mixed; the join-among-idle world test name overclaims (asserts only missed ticks); an unnamed u32::MAX >> 2 in the hostile test. Verified: the drop guard (once, right slot, before the seat is released, no allocation), the content bound, the per-asker floor, the merge resolution.
- Re-check fixes at 3f2c2b0 (main merged before the trim): the leftover is shared round after round in equal parts among clients that used all of theirs and still want, until none is left or none wants; each round spends or drops a client. Cases: [8,40,0] tick 1 starts [8,12,0] (old 18); budget 20, 20 slots, [40,0,40,40] tick 3 starts [8,0,6,6] (old 19); lone client with 4 slots starts 4. Content doc 'as far as its answer slots allow'; 'part' throughout sim.rs; world test renamed a_join_among_seven_idle_players_misses_no_tick; AMPLE_WINDOW named, Stalled renamed Unread. CI 47940394282 green, 367/367. No re-measure: no measured case leaves a part unused while another wants. Budget rule's final wording for the decision is in the worker's report (lead keeps it for finalize).
- Main merged into slice/fit as b3a1f58 (conflicts in terrain.rs and world.rs kept both sides); CI 47942241138 green, 367 tests. Merging into main (now with identity's follow-ups) conflicted on MORK_API_VERSION (identity 12, fit 14, from 11): merged API is 15, and fit's content-set pump limits replace EVENTS_PER_PUMP. Merge commit on branch merge/fit, CI 47943854414 running; main moves to it when green.
- merge/fit CI: 47943854414 suite 122 s of 120 and re-run 47946857945 suite 126 s, both with 372/372 tests passing (Rust step 69 s) and windows green: the merged suite sits just over its budget. Held on the owner's budget call (/home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/drive-calls/2026-12-08-startup-budget.ask.json, suite-budget-variance).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: (perf) the frame that opens a session stalls 22-53 ms initialising the 98 MB block; initialise it lazily or on a worker (B-XPGFJ6GACLA4TNIO)
- [x] backlog: (perf) each server answer slot holds an 8 KB buffer even for a 28 B answer; shrinking it recovers most of the 30 MB the 256 capacities added (fixed: chunk buffers are a pool of their own, capacity.chunk_answers_in_flight; D-6DMUI2ZACVTNRVOB edited)
- [x] backlog: stamp-test can read two same-size edits in one second as clean (B-EHWLN2EK7V5OOUNC)
- [x] learning: tokio's timer step is 1 ms, so a pacer that sleeps per answer caps at about 1000 answers a second (held in code: server/src/pacer.rs#TIMER_GRAIN and Pacer::is_due's doc)
- [x] learning: a slow join hides GPU cost, since the heaviest view never finishes loading inside the run (L-CXZSX7O7KT4JLZLZ)
- [x] perf: join, pump, walk, frame CPU, memory and bandwidth measured on a quiet rob1 and within budget; terrain GPU is over its 7 ms share in the cave view (8.4-9.0 ms) and is the owner's call; not done: the level-tinted debug shots; gaps: the session-open stall, the server's per-seat memory (superseded by the later perf line: terrain GPU 4.8-5.5 of 7 in every view; closing commit)
- [x] backlog: coarse cells hide opaque faces behind glass-only cells and drop or inflate lamps and windows; matters once glass is translucent (B-SNHZZBNG722O3IQE)
- [x] learning: terrain GPU time on rob1 is about 1.0 ms plus 1.17 us a page drawn, so the budget is a page count (L-GD2FKL5WRNUN7H5R, edited)
- [x] decision: answer slots and chunk buffers are separate pools (capacity.chunk_answers_in_flight, 32 shipped, at most answers_in_flight); pump limits live in client content (D-6DMUI2ZACVTNRVOB edited; pump limits D-H5IHV2IDAGC7ZF3S)
- [x] decision: terrain is drawn as runs of 16 quads with a face mask, skipping runs whose faces point away from the eye (D-ZNEPML7YU2PGJMU4, with the coarse levels)
- [x] learning: a wall-time tick percentile over a few dozen ticks in a test that runs its own clients mostly measures the scheduler (L-2F3F3OPZ7SQ2PKS6, with schedstat)
- [x] learning: a linear free-slot scan done twice a claim cost about 400 us on the busiest tick (L-5CVFCGR2T44F2Q76, with the dispatch cost)
- [x] backlog: (perf) record the server's tick busy as thread CPU time beside wall time; the owner decides which one the budget reads (B-7ITDDRXCNE5WEZ4V)
- [x] backlog: (perf) farthest_outside scans every place when the window is full; free_answer and next_deliverable are linear scans (B-53SRRCD4NPSCCU37)
- [x] backlog: the look_from ring reset starves outer chunks while the centre keeps changing (B-ZNXGOICAW5UTVY32)
- [x] backlog: the allocation test's 21 KB first-span growth and its 128-byte allocation are unexplained (B-QRF752VLM37WXGMR)
- [x] backlog: the kept ring beyond the view is horizontal only, because of MAX_SLOTS (B-KNPYPSBAFAV4TXTJ, narrowed to it)
- [x] decision: the answers a tick may start are a server-wide content budget (world.answers_per_tick) shared among seated clients in the tick's order; a per-client cap slowed a lone player's join (D-GMUQHCL2EVCVVUDV)
- [x] learning: on rob1's powersave governor an answer's dispatch costs about 2 us of sim CPU, so a tick can start at most a few thousand (L-5CVFCGR2T44F2Q76)
- [x] learning: /proc/thread-self/schedstat splits a slow tick into on-CPU time and run-queue wait, with no new dependency (L-2F3F3OPZ7SQ2PKS6)
- [x] backlog: (perf) a seat that finishes early in the tick's order leaves its share of answers unused that tick; pass it on (fixed: 3f2c2b0, take_all_asks shares the leftover round after round; D-GMUQHCL2EVCVVUDV)
- [x] backlog: launch-to-first-frame 4.3-5.2 s against 3 s on rob1, mostly the Radeon's cold wake (L-QJRSJPSAI3AV32QW) (B-PYQWHCN7EXOY4HQR, already noted there)
- [x] perf: both open items closed on powersave (pump p99 at most 1.30 ms of 3, eight joins' worst tick 4.7 ms of 8 in the world run); terrain GPU 4.8-5.5 of 7; gap: launch-to-first-frame is the GPU's cold wake, backlogged (closing commit)
- [x] backlog: (perf) the pump's one-frame 3.05 ms spike: recorded as B-MR7P4MBYNIWF7MO2 (B-MR7P4MBYNIWF7MO2)

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
- 2026-12-07 approach: four vertices a quad as an instanced strip, then coarse cells of 2 and 4 voxels past 48 m and 96 m; a coarse cell is solid if any voxel in it is, and a face toward another chunk is hidden only by that chunk's real voxels, so levels cannot crack
- 2026-12-08 phase execute → finalize
- 2026-12-08 merged to main as 210b31e (with task/input-stream-tidy); harvested; B-WJXZDGOVFF6R4WDU, B-JDA7PR5IRUWZ6O6E and B-32BZUWP7VQ3M5PNZ dropped as done or not needed
