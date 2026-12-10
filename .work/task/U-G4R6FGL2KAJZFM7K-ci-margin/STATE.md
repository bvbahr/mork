---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - the non-drawn steps' time on CI is at most 90 s on two consecutive runs of the branch, against 94-108 s on main's line (2026-12-10), with every test kept or replaced by one asserting the same
  - what was cut and what it bought is listed per test or step in Evidence, from nextest's per-test times on CI before and after
  - the build host's whole suite does not get slower; check and the full suite pass
---

# task/ci-margin

## Purpose
Win back CI's margin under the non-drawn steps' 105 s budget (D-4DCUEZRCVRYPM5K4) by making the slowest tests or steps cheaper, not by raising the budget.

## Scope
In: the non-drawn suite steps' cost on CI: the Rust tests' waits on the sim's ticks that no assertion needs, the harness's calls through cargo, the C client test's serial waits.
Out: CI_TEST_BUDGET_SECONDS (the owner's); the world timing tests' bounds (B-LCRKFUSRH743OFQ5, the owner's); the drawn steps; nextest's thread count (a loaded runner is what breaks the wall-time counters).

## Context & constraints
CI's linux runner has 4 cores and nextest runs 4 tests at once. The Rust step is bound by the sum of the tests' times over the 4 slots, not by its longest test: a simulation of nextest's order on the build host's per-test times gives 81 s against a floor of 77 s, and starting the slowest tests first gains under a second. So a test's seconds cut buy about a quarter of themselves on the step, while a serial step's seconds buy themselves whole. No assertion is weakened: a cut test asserts what it did, on at least the work it did.

### Origin
Promoted from backlog: B-CL5LKDCO7HXV6JC7 Win back CI's margin: the non-drawn suite steps reach 105 s of their 105 s budget

### Why
D-4DCUEZRCVRYPM5K4 holds CI's non-drawn steps to 105 s, set about ten seconds over the slowest runs then. On 2026-12-10 four branch runs took 94, 105, 105 and 108 s (CI 48491484068, 48488545529, 48500789740 green; 48497951828 red on task/content-fetch at 108 s with every test passing), so the margin is gone and any branch adding tests goes red on time alone. The decision's answer is cheaper or moved tests, not a raised budget.

### Notes
Start from nextest's per-test times in a recent CI log (`gh run view <id> --log`): the slowest tests and steps by share of the 105 s, the server world tests first (several run 10–22 s each), then whether the doc tests, asan runs or the C client steps can be cheaper. Measure the CI time before and after on two runs each. Raising CI_TEST_BUDGET_SECONDS is the owner's call, not this item's.


## Next
Held for the owner: the criteria are met again on the branch as merged with content-fetch (77 and 76 s on two consecutive CI runs of the final code); the open cuts (the dig builders' building, the leave-and-join's warm-ups) were not needed. Not merged.

## Evidence

### Before: main's line on CI, 2026-12-10
Non-drawn steps, s (the 105 s budget):

| run | measurement glue | rust tests | doc | client linux | ui | client asan | ui asan | other | non-drawn |
|---|---|---|---|---|---|---|---|---|---|
| 48501788595 | 6 | 70 | 0 | 8 | 1 | 7 | 2 | 0 | 94 |
| 48500789740 | 9 | 76 | 1 | 8 | 1 | 8 | 2 | 0 | 105 |
| 48488545529 | 9 | 76 | 1 | 8 | 1 | 7 | 2 | 1 | 105 |
| 48497951828 (task/content-fetch) | 7 | 72 | 1 | 13 | 1 | 12 | 2 | 0 | 108 |

The Rust step is 70-76 s of 94-108 (72 %); nextest's slowest tests on CI, s: the two roofs 17.0-19.8, the join among seven idle players 10.5-17.9, the view distance walked 11.6-15.3, eight walking players 14.6-14.9, the allocation pair 11.6 and 12.6-12.9, eight builders 12.2-12.4, the doll's walker 11.5, the lossy edits and lossy dig 10.0-12.2. content-fetch's client steps each carry a new 5 s scenario, "a server of other content, fetched once".

On the build host (nextest -j 4, as CI): the tests sum to 310 s, 183 s of it mork-server::world. Where the cut tests' time went: each read of the server's state (`chunk_state`, `column_state`) and each edit is a desk request answered at the next tick, 33 ms; the edits scenario read its 48 chunks one after another twice (3.2 s of its 5.5 s), the roof its 25 columns four times, and the roof laid 4096 voxels twice at the content's 24 a tick (11.4 s of its 17.5 s). The measurement glue ran the harness through `cargo run` 57 times, 3.8 s of its 6.8 s. The client test waited out the full server's 2 s idle timeout by itself before the next scenario, and its stale-join stand-in slept 1 s.

### Cuts
| cut | where | what it asserts after | before → after on the build host |
|---|---|---|---|
| the server's state read together (`support::read_together`), as `fill` edits | world.rs: the edits scenario's books, the roof's settled light, the dig's settle | the same reads, made by the desk's callers at once | edits clean 6.4 → 3.5 s, lossy 11.1 → 7.1 s; part of the roof's cut |
| the roof and the doll's floors laid on a desk twice the content's (`support::laying_desk`, `support::lay`) | world.rs roof, doll.rs | the same claims, with twice the edits in a laying tick: the clean roof still reached its client as 8193 deltas and no refetch; at four times it fell back to 50 column refetches, so twice | roof 17.5 → 9.0 s, lossy roof 17.9 → 9.8 s; the doll's three 11.5/5.8/4.9 → 10.8/5.2/4.2 s |
| the suite's harness run as built (`MORK_HARNESS`), not through `cargo run` each call | env.sh, test.sh, measure-test.sh | unchanged | measurement glue 5.7-11.4 → 2.5-3.5 s |
| the full server's lost-session wait overlapped with the scenarios after it; the stale-join stand-in starts 0.3 s late, after player_join's first looks | client-test.sh | the same scenarios and counts; the stand-in still starts after the first look, which a log not emptied would fail | client linux 8.1 → 5.8-6.4 s |
| content-fetch's "fetched once" scenario (merged from main) visits on the short view distance's client content, as the session scenarios do, not the base set's: each visit waited 3 s for the base set's view distance to fill before its 10 ticks | client-test.sh | the same: two visits to a server of other content, the content held, sent once; the view distance is the client's own, not fetched | client linux 17.8 → 5.6 s, asan 16.1 → 5.7 s (each visit's playable 3.1 s → 0.1 s) |

The build host was loaded throughout (load average 7-25 on 8 cores), so its whole-run sums are noise; the times above are of the cut tests, which wait on ticks.

### After: the branch on CI
| run | commit | measurement glue | rust tests | doc | client linux | ui | client asan | ui asan | other | non-drawn |
|---|---|---|---|---|---|---|---|---|---|---|
| 48508615787 | 96742981 | 2 | 64 | 0 | 5 | 1 | 5 | 2 | 0 | 79 |
| 48510828444 | 2f1bc656 | 3 | 71 | 1 | 5 | 1 | 6 | 2 | 0 | 89 |
| 48514568752 | a3af15a9 (main and content-fetch merged; review fixes) | 2 | 60 | 0 | 10 | 1 | 10 | 2 | 1 | 86 |
| 48517385611 | 6deb5774 (fetched once on the short view distance) | 2 | 61 | 1 | 5 | 0 | 5 | 2 | 1 | 77 |
| 48520154838 | 0a2ca485 (the same code) | 2 | 59 | 0 | 6 | 1 | 5 | 2 | 1 | 76 |

48514568752 carried content-fetch's scenario as it came (5 s a client step); the two view-distance tests both ran short (11.1 s each) that time, so its 86 s is the low end of that line, which led to the fetched-once cut above.

nextest on CI names a test's time only past its 10 s slow mark, so a cut test that falls under it reads "under 10 s". Per test, s, main's four runs → the branch's two:

| test | before | after |
|---|---|---|
| roof: a roof above the interest volume | 17.0-17.5 | under 10, both |
| roof: known on a lossy link | 17.7-19.8 | under 10, both |
| dig: lossy link | 10.5-12.2 | under 10, both |
| edits: lossy link | 10.0-10.6 | 10.2, under 10 |
| doll: a watcher derives the walker's doll | 11.5 | 10.5, 10.5 |
| untouched, for the noise: the join among seven | 10.5-17.9 | 10.8, 20.0 |
| untouched: the view distance walked | 11.6-15.3 | 12.1, 18.2 |
| untouched: eight walking, eight builders, the allocation pair | 14.6-14.9, 12.2-12.4, 11.6 and 12.6-12.9 | unchanged within 0.2 |

The second run's 7 s more Rust step is the two untouched view-distance tests, 16 s slower between them than in the first: those two, which open the client's default view distance and are held by B-LCRKFUSRH743OFQ5's bounds, now decide whether a run lands at 80 or 90.

The build host's whole suite, main (314a4c6b's tests and scripts) then the branch, back to back at load 5-9: 119 s then 96 s of its 120, both passing; the non-drawn steps 65 then 55 s (Rust tests 41 then 39, glue 4 then 2, client linux 8 then 5, client asan 7 then 5).

After the review and both merges (6deb5774, 0a2ca485), the full suite four times at load 12-25 from other worktrees: the Rust tests failed only world wall-clock tests, every one passing alone (load 9-17): at load 12-13 twice only the join among seven, 701 of 702; at load 20-25 the six of eight walking, eight builders, eight opening view distances, the join among seven, the lossy edits ("the sim waited for loads") and the lossy roof ("the roof darkens the surface", backlog below). The steps after the Rust tests, which the suite skips once one fails, then ran one by one, all passing: doc tests, client linux 5.5 s, unit, ui analyze, ui linux, the three window steps, client asan 5.2 s, unit asan, ui asan.
- Merged to main as 2168117e after main merged into it clean (all test targets built, check 46 s of 60). Its last two CI runs 76 and 77 s of 105 (criterion ≤90 met); review: no Must, both Shoulds fixed. The lead accepted the fetched-once scenario's short view distance (same assertions).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning (L-UFLJ4CIJEFEELKTO): CI's Rust step is throughput-bound on its 4 cores (sum of test times over 4 slots), not long-pole-bound: a test's seconds buy a quarter of themselves on the step, a serial step's seconds buy themselves whole; each server state read or edit from a test waits for the sim's next tick (`Desk::call`, one tick at the content's TICK_HZ), so reads in a loop are the hidden cost
- [x] backlog (noted on B-LCRKFUSRH743OFQ5): the join among seven idle players and the view distance walked spread 10-20 s each on CI's runner, and their spread, not the suite's mean, now decides whether the non-drawn steps land near 80 or 90 s; with B-LCRKFUSRH743OFQ5
- [x] backlog (B-KUWWNEWBO6MQD4L5): further cuts if the margin is wanted wider: the dig builders' 8 s of building and the leave-and-join's two 4 s warm-ups (whose doc speaks of network buffers, though it counts only the sim and generation threads), each a quarter on the step
- [x] process (dropped: the lead's foreground guard hook, by design): a subagent's foreground call is moved to the background after 180 s, so the brief's `timeout 590 tail --pid` waits in 170 s pieces instead
- [x] backlog (B-FUDEEQK5O4WWAZNR): the roof's `settled_light` calls the light settled after 40 still 5 ms frames once the client holds the server's heights; on a loaded host the client's meshes lag longer than that, and the lossy roof failed "the roof darkens the surface" in the full suite at load 20-25 (passing alone), as spawn-standing saw it on main: settle on the meshes being of the heights held, not on stillness
- [x] perf (no game surface; nextest threads in B-KUWWNEWBO6MQD4L5): test-time work only, no game performance surface; done: the cuts above; not done: nextest's thread count on CI (tests wait on ticks, so 4 slots leave cores idle, but more slots load the wall-time counters B-LCRKFUSRH743OFQ5 holds); gaps: none beyond that

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 read four CI runs and profiled the suite on the build host; cut the tick-paced reads and laying, the harness's cargo runs and the client test's serial waits
- 2026-12-10 two CI runs of the branch, 79 and 89 s; the build host's suite 119 s on main, 96 s on the branch; held for the owner
- 2026-12-10 review: the clean roof asserts a delta for every edit and no refetch; main merged twice (the lead's d0010e71, then content-fetch)
- 2026-12-10 content-fetch's fetched-once scenario on the short view distance; CI 86, 77, 76 s; held for the owner
- 2026-12-10 phase execute → finalize
