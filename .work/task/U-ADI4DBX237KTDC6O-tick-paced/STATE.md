---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Each slow scenario's wall time is accounted for (tick pacing, ticks past what its assertions need, sleeps, or real work), and the scenarios that measure a budget over a real-time window keep it, with the reason said
  - The scenarios cost less wall time with every assertion kept, shown per test before and after, locally and on CI
  - Any server change is one way, with no test-only branch in hot code
  - CI's rust tests step reads well under 60 s on two runs, linux and windows green
  - CI's log names every Rust test that runs past 10 s with its time, so the step's binding tests stay visible
---

# task/tick-paced

## Purpose
CI's Rust test step is bound by the sum of its scenarios' wall times over four threads, most of them waiting on the server's ticks; make them cheaper without losing what they prove, so the counted suite has room again.

## Scope
In: the server's tick-paced scenarios (server/tests), the desk's pacing of the operator's requests (server/src/desk.rs, sim.rs) where it wastes ticks, nextest's report of the slow tests.
Out: a test clock that runs the sim faster than real time (game time is wall time, D-ACRGUUGY43XFEXGW; the steady and burst rates are per wall second); moving a scenario out of the suite; the budgets themselves.

## Context & constraints
D-4DCUEZRCVRYPM5K4: CI holds every counted step but the drawn ones to 105 s; the Rust step was 67-78 s of it. Tests are judged on the sim thread's CPU (L-2F3F3OPZ7SQ2PKS6), so a window that measures a rate per second or a budget over a span of ticks keeps its length.

### Origin
Promoted from backlog: B-VOT7QAKPXBHPKKGN CI's tick-paced rust scenarios bound the counted suite on slow runners

### Why
CI's rust tests step swings 67-78 s with the runner and is bound by the sum of its tests' times over the runner's four threads (about 350 s of tests, most paced by the server's ticks: the view distance walked 40 s, the two roof scenarios 31-33 s, the eight-player scenarios 13-20 s), so on the slowest runners the counted suite still reads about 97-98 s of 105 (task/ci-headroom, CI 48274027087 and 48271304006).

### Notes
- The next suite growth there needs cheaper tick-paced scenarios, or one that cannot fit moved to a named run as D-4DCUEZRCVRYPM5K4 allows.


## Next
Dispatch CI on the opening commit for per-test times before any change; then the desk and the scenarios.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
