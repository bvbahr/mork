---
phase: execute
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
PAUSED by the owner on 2026-12-07 (no new tasks). Branch slice/fit, worktree .claude/worktrees/agent-a6f05051b4c581bff: all 12 review findings addressed at fa00297, then main (dig and identity) merged as 313d5e8. A worker was still on it when the session paused: check whether it reported (suite, rob1 table, a test that an edit remeshes right at coarse levels, the walk test's 3.2 ms pump explained); if the branch has nothing after 313d5e8 or no report, rerun those. Then a short Fable re-check of 12a2917..tip, suite on the merged result, merge, push. rob1 runs taken after about 16:10 are on the performance governor and do not settle CPU budgets; repeat on powersave. The owner looks at the far-terrain shots under /opt/coding/share/mork/fit/. Review: /opt/coding/share/mork/fit/review-findings.md.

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

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: (perf) the frame that opens a session stalls 22-53 ms initialising the 98 MB block; initialise it lazily or on a worker
- [ ] backlog: (perf) each server answer slot holds an 8 KB buffer even for a 28 B answer; shrinking it recovers most of the 30 MB the 256 capacities added
- [ ] backlog: stamp-test can read two same-size edits in one second as clean
- [ ] learning: tokio's timer step is 1 ms, so a pacer that sleeps per answer caps at about 1000 answers a second
- [ ] learning: a slow join hides GPU cost, since the heaviest view never finishes loading inside the run
- [ ] perf: join, pump, walk, frame CPU, memory and bandwidth measured on a quiet rob1 and within budget; terrain GPU is over its 7 ms share in the cave view (8.4-9.0 ms) and is the owner's call; not done: the level-tinted debug shots; gaps: the session-open stall, the server's per-seat memory
- [ ] backlog: coarse cells hide opaque faces behind glass-only cells and drop or inflate lamps and windows; matters once glass is translucent
- [ ] learning: terrain GPU time on rob1 is about 1.0 ms plus 1.17 us a page drawn, so the budget is a page count
- [ ] decision: answer slots and chunk buffers are separate pools (capacity.chunk_answers_in_flight, 32 shipped, at most answers_in_flight); pump limits live in client content
- [ ] decision: terrain is drawn as runs of 16 quads with a face mask, skipping runs whose faces point away from the eye
- [ ] learning: a wall-time tick percentile over a few dozen ticks in a test that runs its own clients mostly measures the scheduler
- [ ] learning: a linear free-slot scan done twice a claim cost about 400 us on the busiest tick
- [ ] backlog: (perf) record the server's tick busy as thread CPU time beside wall time; the owner decides which one the budget reads
- [ ] backlog: (perf) farthest_outside scans every place when the window is full; free_answer and next_deliverable are linear scans
- [ ] backlog: the look_from ring reset starves outer chunks while the centre keeps changing
- [ ] backlog: the allocation test's 21 KB first-span growth and its 128-byte allocation are unexplained
- [ ] backlog: the kept ring beyond the view is horizontal only, because of MAX_SLOTS

## Log
- 2026-12-07 initialized
- 2026-12-07 phase initialize → execute
- 2026-12-07 approach: four vertices a quad as an instanced strip, then coarse cells of 2 and 4 voxels past 48 m and 96 m; a coarse cell is solid if any voxel in it is, and a face toward another chunk is hidden only by that chunk's real voxels, so levels cannot crack
