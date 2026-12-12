---
phase: finalize
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - measure-test's bundled case waits on bundle.sh's wait line, with no fixed window and no shared stale marker
  - three consecutive loaded whole-suite runs on gpc21 pass with no rerun
---

# task/bundle-wait

## Purpose
Prove bundle.sh waits for a later build without assuming how quickly it starts.

## Scope
In: the two `bundled` cases in `scripts/measure-test.sh` and their loaded correctness evidence.
Out: production locking, budget changes and measurement on the build host.

## Context & constraints
D-XZPKTZAKR3B25SHE permits hang guards, not speed assertions. L-QVANECC5AZS4TZCJ rules out the
host-only `waitfor` tool in repo scripts. A local `waitfor` reads each child's pipe into a fresh log;
EOF before the exact lock-wait line fails the case. The child runs under a hang guard.

### Origin
Promoted from backlog: B-DK4TGFGXNF4FHYD2 measure-test's bundle case gives bundle.sh a fixed 10 s to reach its wait

### Why
scripts/measure-test.sh's `bundled` gives bundle.sh a fixed 10 s to reach its wait on the build lock, then lets the lock go either way. On the build host under load (2026-12-11, load average 31) bundle.sh had not reached it in time, so the case failed with the right refusal but no waiting line. A bound on time is a guess at the machine's speed; the case should wait on bundle.sh reaching its wait.

### Notes
Log: merge-ans-test3.log in the build host's build folder (regenerable, may be gone).
Failed again at load 17 in task/size-trend. Wait on bundle.sh's wait line through waitfor, with no fixed window.


## Next
Review the bundle fix. The three-pass criterion remains open: hand the cache failure to the lead for triage before a new series, with no concurrent check in this checkout.

## Evidence
[Proofs, checks and suite logs](http://10.11.1.21:8765/_/s/oq7eir3iul), 2026-12-12, gpc21.

- Ran `scripts/measure-test.sh` directly with the debug harness as in the suite: three passes, then a fourth with four parallel `yes` processes (one-minute load 37.25 → 35.49). No retry.
- Planted an exit 1 in place of `build_lock_take bundle`, then restored it. `measure-test.sh` exited 1 in 0.779 s, naming the missing wait and printing the planted refusal.

- `env -u MORK_OUT mise run test`, back to back under other sessions' load, no retry. Load is the one-minute average at start and finish. Only run 3 printed suite seconds; these are not budget judgements.

| Run | Load | Exit | Suite | Rust tests | Slowest three (s) |
|---|---|---|---|---|---|
| 1 | 65.19 → 30.45 | 1 | incomplete | not started | — |
| 2 | 30.45 → 20.29 | 100 | incomplete | 937 passed, 1 failed, 9 skipped | crowd 27.2, steady allocation 18.2, glowstick and night hunt 17.9 |
| 3 | 20.29 → 13.98 | 0 | 97 s | 938 passed, 9 skipped | crowd 26.7, steady allocation 18.3, glowstick and night hunt 17.9 |

- [Run 1](http://10.11.1.21:8765/_/s/tj737dmi4q) failed in `build linux` before measurement glue: I ran a second check concurrently, and the generated header defined `MORK_API_DIGEST` twice. The same error failed that check's C analysis. The initial cold check passed every stage but took 250 s of 60; `mise run check` alone after run 3 passed in 17 s.
- [Run 2](http://10.11.1.21:8765/_/s/fu6ieksbbu) passed measurement glue (4 s), then `content::cache::tests::placings_together_from_threads_leave_whole_entries_within_the_bound` failed at `core/src/content/cache/tests.rs:323` with `Unwritable` (File exists, os error 17). Run 3 passed measurement glue (3 s) and the rest of the suite.
- Three consecutive whole-suite runs on gpc21 at f6672c20, run by the lead one after another with nothing else in this checkout (2026-12-12, 18:57-19:04): load 18.3, 20.0, 11.9; all pass, 938 passed and 9 skipped each; suite 135, 97 and 94 s of 151; no rerun. Logs /scratch/agent1/mork/U-RES5UPKXPJ4REYQT-serial. Review (bundle-wait-review): the change passes; its Must was these runs; its Should is B-JFXWCTK3AA5HLI52.

## Harvest
- [x] perf: test synchronization only; no new case, polling delay, production path or budget change. The loaded runs check correctness, not performance. No performance gap identified.
- [x] backlog: lead to triage run 2's concurrent cache placement failure (Evidence); outside this task. → B-JFXWCTK3AA5HLI52
- [x] process: → L-BZNCOJTZ6AWDXIY5. I overlapped check and test on the same checkout. Both generate `mork_core.h`; the header got two digest definitions. Keep those commands serial in one checkout.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Replaced both cases' polling window and shared output. Direct proofs passed; one of three suites passed, no retries.
- 2026-12-12 phase execute → finalize
