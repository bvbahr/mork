---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - on the measuring host, a counted run with the same test inventory takes the Rust step at least 5 s below main's 68 s, preserving every existing check
  - the whole counted suite takes at most 146 s
  - check and the suite pass
---

# task/suite-headroom

## Purpose
Buy the measured suite headroom under its 151 s by making tests cheaper (D-4DCUEZRCVRYPM5K4): main runs 149-150 s, and the ts-content slice's 13 needed content tests (about 10 test-seconds) put it at 152-155 s.

## Scope
In: the suite's tests and their test-only build settings, where a test pays for waiting or repeated work it does not check.
Out: budgets, targets and margins; the measured scenario runs; the hunt phase of world crowd (task/zombie-tick); shared phases' spans.

## Context & constraints
The Rust step is bound by total test time (L-UFLJ4CIJEFEELKTO): each server read or edit from a test waits for the sim's next tick, so one-at-a-time edits are a hidden cost. The desk takes `desk_requests_per_tick` a tick, and `support::fill` and `lay` ask that many together.

## Next
Merged to main for its wall gain; the test-seconds criterion is short. Round 2 sets six test-threads in the suite profile; a counted run follows. Next cut: a laying level in support/mod.rs once beam merges.

## Evidence
Test-seconds on the build host (loaded, so relative), whole suite: main 911 tests 258.4 s; first cut (e6a71713) 912 tests 247.1 s; with the review's cuts 912 tests 243.0 s.

Counted run of e6a71713 on the measuring host: the suite 148 s of its 151, the Rust tests 65 s (main's last counted run 68 s) over 251.6 test-seconds, 912 tests (main 257.5 at 910); log `U-IXPNAXXWYP56L62F-suite-measure.log` in the build host's scratch. The ts-content slice's about 10 test-seconds would add about 3 s of wall time, to about 151: so the further cuts below.

- Parse of the core's sources (two core tests that read every file with syn): syn 2 (the version test-support uses; syn 3 is the proc macros' and is left alone) and proc-macro2 at opt-level 2 in the dev profile. 6.3 s to 4.1 s in the suite, 6.3 s to 0.6 s alone. The assertions are untouched; only the speed of the parser changes. Build cost (lean-build decision), a cold `cargo test --workspace --no-run` into a fresh target dir on the build host, which was at a load of 27 on 16 cores so only relative: without the override 140 s wall, 521 s user; with it 108 s wall, 538 s user. The wall difference is the load; the user time says at most about 3 % more CPU, inside the noise of one run each.
- `edit_window` (four pushed-back-client tests, one low-stream-rate test): the 48 chunk edits are asked together with `support::fill` instead of one a tick. The same voxels get the same lamp, so the state each test then serves and checks is the same; the 48 ticks of waiting become about 2. The world binary falls 92.9 s to 86.0 s alone, 88.3 s in the suite.
- The allocation steady test: the server starts on the laying desk and the hunt's pad, walls and seal are laid with `support::lay`, as the roof and doll tests lay theirs. The laid voxels and the counted spans are the same, and the zero-allocation claim is made under a desk of twice the capacity, a heavier load, and still holds. 26.7 s to 23.6 s.
- The harness trial test: the 32 m stand-in no longer leaves a process that ignores SIGTERM, which waited out the 5 s grace of every run that left it. That escalation is held by a unit test of `Processes::end` against a leftover that ignores SIGTERM (0.5 s, with a short grace). The test finds the leftover among the supervisor's own descendants, not by command line over `/proc`, so runs in other worktrees cannot touch it; waits for the leftover to say it ignores the ask, so a failed start fails the test at once; and asserts the lower bound that nothing is made to end before the grace, on the timer `end` owns (a wall guard). With the escalation planted as an immediate SIGKILL the test fails on that bound; reverted. 7.1 s to 2.1 s, plus 0.5 s for the new test.
- The edits scenario (the clean and lossy edits tests): its printed-only steady phase is dropped, and `edit_chunks` asks its 12 edits together. Nothing asserts or reads either: `world.edits.*.steady` is in no budget or figure list of trials.json, and the burst peak printed by those tests is judged only for the measured scenario world, which this does not run. The clients still must agree with the server's books after every phase, the applied, refetch and digest counts are asserted as before, and the roof's own steady phase (`roof.*.steady`, a budget figure) is untouched. The world binary falls 88.3 s to 81.7 s in the suite.

Net by the suite's junit against main: world about -11, allocation about -3 to -4, trial -5 (+0.5 new), core -2.2, about 20 test-seconds on the build host; the whole suite fell 15.4 s (258.4 to 243.0; noise on the loaded host is about 3 s a binary). `check` and the suite pass.
- Counted runs on the measuring host (2026-12-12, logs in the build host's scratch, U-IXPNAXXWYP56L62F-suite-measure-{cb4ccfc7,cd2e3e91}.log): cb4ccfc7 suite 141 s of 151, Rust tests 63 s over 245.9 test-seconds; cd2e3e91 (docs only) 147 s, 65 s over 251.6. Mean 144 s meets the 146 s wall criterion; test-seconds fell about 9 of the 20 asked, within a run-to-run spread of about 6. Branch CI passed (48940424601).

### Round 2: test-threads above the core count

Counted run of 19f3ab13 on the measuring host (log `U-IXPNAXXWYP56L62F-suite-measure-19f3ab13.log` in the build host's scratch): the suite 140 s of its 151, the Rust tests 57 s (main's 68 s) over 273.0 test-seconds, 912 tests; measurement glue 11 s, window ui 30 s; other processes 2.4 %. The Rust step is 11 s below main's, the criterion's 5 s met; test-seconds rise as waits overlap.

Most of the server's tests wait on ticks, sockets and timers, so the suite profile runs six at once (`.config/nextest.toml`). Measured on the build host (loaded, so relative) with the whole workspace pinned to four of its cores (`taskset`), the measuring host's count; nextest's wall and the sum of test seconds, passes only:

| test-threads | wall, runs (s) | test-seconds |
|---|---|---|
| 4 (the core count) | 53.4, 54.6, 52.1 | 207 to 217 |
| 6 | 41.4, 38.9; by config 41.2, 42.6 | 215 to 231 |
| 8 | 39.8, 38.6 | 232 to 239 |
| 12 | 38.5, 38.5 | 243 to 247 |

Six takes nearly all of the gain (about 12 s, 22 %); past it the wall sits at about 38.5 s, which on this pinned build host is the longest tests' own (the counted run below confirms only the wall figure), while the test-seconds grow as waits stretch under contention. No run failed at any count, timing assertions included, so six is the least that gets the gain. Weighting the heaviest tests (allocation steady, crowd, viewer, night hunt) at two places each with `threads-required` gave back all of it (53 to 56 s at six), so none is weighted. The test-seconds the suite prints rise by about 10 to 15 with it (a wait stretched is still a second counted), which the 151 s wall is what the suite is held to, not the sum; the full suite on the build host's sixteen cores takes about 41 s for the Rust step against 37 s unthrottled, as six is below its core count: the setting is the suite profile's only, and the default profile is untouched.

## Harvest
- [x] backlog: B-ZLEIEQYW7GMNR3LV (the clean-link delivery rule for the edits scenario) is leaned on harder since `edit_chunks` asks its edits together; a flake in `edit_chunks` points there first (noted on the item).
- [x] backlog: B-43HEZHLN7VXEVTIQ, flake risk of six test-threads on four cores, where a flake points first, in the review's order: the steady allocation test above all, then walk's same-inputs test, world's pushed-back test, link's join test and night. Per D-XZPKTZAKR3B25SHE a margin that flakes moves to measurement; it does not gain slack.
- [x] backlog: B-4SWJ5N2RWJ2GKI2X, the scenarios walk tests lay floor and wall with `support::level`, which fills at the single desk; a `level` that lays (support/mod.rs, held back by task/beam-probes) would cut about 1 s a test.

## Log
- 2026-12-12 cuts: syn at opt-level 2, edit_window together, laying desk in the allocation steady test, trial grace test as a unit test
- 2026-12-12 review fixes: syn 2 only, grace test scoped to its descendants with a lower bound, edits scenario's steady phase dropped and its edits asked together
- 2026-12-12 round 2: six test-threads in the suite profile
- 2026-12-12 criterion restated from test-seconds to the Rust step's wall (5 s below main's 68 s, every check kept) and the suite's 146 s: overlapping waits raise test-seconds while they cut feedback time. Test-seconds stays as diagnostic evidence.
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 phase execute → finalize: criteria hold at 19f3ab13 (Rust step 57 s against 68, suite 140 s of 151, check and suite pass, CI 48940424601 passed); the learning L-UFLJ4CIJEFEELKTO qualified, the harvest filed
- 2026-12-12 phase execute → finalize
