---
phase: execute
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
A second CI run of the branch, to show the 90 s twice in a row; then the build host's full suite.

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

The build host was loaded throughout (load average 7-25 on 8 cores), so its whole-run sums are noise; the times above are of the cut tests, which wait on ticks.

### After: the branch on CI
| run | commit | measurement glue | rust tests | doc | client linux | ui | client asan | ui asan | other | non-drawn |
|---|---|---|---|---|---|---|---|---|---|---|
| 48508615787 | 96742981 | 2 | 64 | 0 | 5 | 1 | 5 | 2 | 0 | 79 |

nextest's slow tests (over 10 s) on 48508615787, s: eight walking players 14.6, the allocation pair 11.6 and 12.8, eight builders 12.2, the view distance walked 12.1, the join among seven 10.8, the doll's walker 10.5, the lossy edits 10.2. Both roofs and the lossy dig fell under the 10 s mark (17.0-19.8 and 10.5-12.2 before).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: CI's Rust step is throughput-bound on its 4 cores (sum of test times over 4 slots), not long-pole-bound: a test's seconds buy a quarter of themselves on the step, a serial step's seconds buy themselves whole; each server state read or edit from a test costs a tick, 33 ms, so reads in a loop are the hidden cost
- [ ] backlog: task/content-fetch adds a 5 s scenario to client-test.sh, run twice (linux, asan): 10 s of the non-drawn budget on merge
- [ ] perf: test-time work only, no game performance surface; done: the cuts above; not done: nextest's thread count on CI (tests wait on ticks, so 4 slots leave cores idle, but more slots load the wall-time counters B-LCRKFUSRH743OFQ5 holds); gaps: none beyond that

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 read four CI runs and profiled the suite on the build host; cut the tick-paced reads and laying, the harness's cargo runs and the client test's serial waits
