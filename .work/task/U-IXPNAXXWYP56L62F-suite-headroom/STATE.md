---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - the Rust tests' test-seconds on the measuring host fall by at least 20 below main's 257.5 at the same tests, with every check each changed test made still made
  - a counted suite run of main with the change, on the measuring host, takes at most 146 s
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
Measured counted run on the measuring host by the parent; then decide whether more is needed (Harvest).

## Evidence
Test-seconds on the build host (loaded, so relative), per binary, whole suite before and after: 911 tests 258.4 s, then 912 tests 247.1 s; per change below, from the same runs.

- Parse of the core's sources (two core tests that read every file with syn): syn and proc-macro2 at opt-level 2 in the dev profile. 6.3 s to 4.1 s in the suite, 6.3 s to 0.6 s alone. The assertions are untouched; only the speed of the parser changes.
- `edit_window` (four pushed-back-client tests, one low-stream-rate test): the 48 chunk edits are asked together with `support::fill` instead of one a tick. The same voxels get the same lamp, so the state each test then serves and checks is the same; the 48 ticks of waiting become about 2. The world binary falls 92.9 s to 86.0 s alone, 88.3 s in the suite.
- The allocation steady test: the server starts on the laying desk and the hunt's pad, walls and seal are laid with `support::lay`, as the roof and doll tests lay theirs. The laid voxels and the counted spans are the same, and the zero-allocation claim is made under a desk of twice the requests, a heavier load, and still holds. 26.7 s to 23.6 s.
- The harness trial test: the 32 m stand-in no longer leaves a process that ignores SIGTERM, which waited out the 5 s grace of every run that left it. That escalation is held by a unit test of `Processes::end` against a leftover that ignores SIGTERM (0.5 s, with a short grace and no wall-clock assertion). 7.1 s to 2.1 s, plus 0.5 s for the new test.

Net by the suite's junit: world -4.6, allocation -4.2, trial -5.0 (+0.5 for the new test), core -2.2, about 16 test-seconds; the whole-suite total fell 11.3 s (noise on the loaded host is about 3 s a binary). Short of the 20 asked: see Harvest. `check` passes; the suite passes.

## Harvest
- [ ] backlog: `Scenario::edit_chunks` (world edits tests) edits 12 chunks twice one a tick; asking them together saves about 1.6 s but changes the burst shape that is printed.
- [ ] backlog: the scenarios walk tests lay floor and wall with `support::level`, which fills at the single desk; a `level` that lays (support/mod.rs, held back by task/beam-probes) would cut about 1 s a test.
- [ ] backlog: nextest `test-threads` above the core count: most of the long tests are tick-bound and wait rather than compute, so more of them in flight shortens the wall without cutting test time.
- [ ] backlog: the printed-only steady phases (`STEADY_FRAMES`, about 1.2 s each in the edits tests) have no consumer.

## Log
- 2026-12-12 cuts: syn at opt-level 2, edit_window together, laying desk in the allocation steady test, trial grace test as a unit test
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
