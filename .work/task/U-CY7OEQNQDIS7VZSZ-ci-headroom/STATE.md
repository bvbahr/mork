---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - The per-step times of main's green CI runs since CI_TEST_BUDGET_SECONDS was set (ca0c3bd1) are tabulated here, about 5 runs including 48260931457 and 48265197965, naming the counted steps that grew
  - Two CI runs of task/ci-headroom are green and their "the suite but its drawn steps took" line reads about 95 s or less
  - 'No test is lost: the nextest count and every suite step of those runs match main''s, or a test moved to a named suite run is named here with why'
  - CI_TEST_BUDGET_SECONDS stays 105 in mise.toml
---

# task/ci-headroom

## Purpose
Give CI's counted suite steps back about ten seconds of headroom under CI_TEST_BUDGET_SECONDS (105 s), which D-4DCUEZRCVRYPM5K4 sets about ten seconds over the slowest run, by making the suite cheaper rather than raising the figure.

## Scope
In: the counted steps of scripts/test.sh on CI (stamp enforcement, prune builds, rust tests, client/unit/ui linux and asan, ui analyze): find which grew, make them cheaper without losing coverage, or move a test that cannot fit to a named suite run on purpose.
Out: the budget's figure; the drawn steps and the builds, which the budget does not count; the build host's whole-suite budget.

## Context & constraints
D-4DCUEZRCVRYPM5K4 (structural) holds CI's counted steps to 105 s and says a change that would break a budget makes tests cheaper or moves them. Coverage must stay as it is.

### Origin
Promoted from backlog: B-5LOS34HZJEYYLYY5 CI's counted suite has lost its headroom under the 105 s budget

### Why
D-4DCUEZRCVRYPM5K4 holds CI's counted steps to 105 s, "about ten seconds over the slowest" run it was set on. That margin is gone: main's batch38 run 48260931457 counted 103 s, and task/measure-gate after merging main counted 107 s on a slow runner (48264358569, its build 119 s against 90 s before), failing Test with every check green. Any slow runner can now fail main.

### Notes
- Per D-4DCU the fix is the suite, not the budget: find which counted steps grew since the budget was set (the per-step times CI prints, across the runs since), and make them cheaper or move a test that cannot fit to a named suite run on purpose. Raising CI_TEST_BUDGET_SECONDS is a change of D-4DCU's figure and only on purpose, with the evidence.
- stamp-test took 12 to 15 s across these runs.


## Next
Find which counted steps grew across main's CI runs since the budget was set, then make them cheaper.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Per-step times, in seconds, of main's green CI runs since the move to bvbahr/mork (the first run CI keeps; the budget was set at ca0c3bd1 the day before, on runs of the old origin). Counted steps only; unit linux, ui analyze and unit asan are 0 s and prune builds 0-1 s in every run:

  | run | stamp | rust | client linux | ui linux | client asan | ui asan | counted | whole |
  |---|---|---|---|---|---|---|---|---|
  | 48222959042 | 8 | 77 | 5 | 1 | 5 | 3 | 99 | 146 |
  | 48229574132 | 8 | 67 | 4 | 1 | 5 | 2 | 87 | 131 |
  | 48235487632 | 9 | 70 | 5 | 1 | 4 | 2 | 91 | 136 |
  | 48246424405 | 12 | 75 | 5 | 1 | 5 | 2 | 101 | 147 |
  | 48253420497 | 11 | 68 | 5 | 1 | 5 | 2 | 92 | 136 |
  | 48260931457 | 13 | 77 | 5 | 1 | 5 | 2 | 103 | 143 |
  | 48265197965 | 11 | 72 | 5 | 1 | 5 | 2 | 96 | 138 |
  | 48265245637 | 11 | 70 | 5 | 1 | 5 | 2 | 94 | 139 |

  What grew is stamp enforcement, 8-9 s to 11-13 s, as the void-rung, deploy-lock, evidence-runs and shot-display tasks added stamp ends and waits for quiet to it. The rust tests swing 67-77 s with the runner (446 tests then, 485 now) and the other counted steps hold at 13 s together, so the rust step's swing and stamp-test's growth together took the headroom.
- stamp-test, traced locally (bash -x with timestamps): seven of its stamp ends besides the two real ones each ran top for about a second (`load`, stamp.sh), and its fourteen waits for a quiet host sampled 0.2 s each. 317a7ead gives the seven a stand-in for top; 5c0b4b5f samples 0.05 s. Locally, on a host at load 7-20, 14.8 s became 9.1-9.5 s.
- The rust tests, run locally at four threads (as CI's runner has) with per-test times: 89.6 s wall for about 350 s of test time, so the step is bound by the sum of its tests' times over four threads, not by one long test; the longest are the view distance walked (40 s), the two roof scenarios (31-33 s) and the eight-player scenarios (13-20 s), each paced by the server's ticks.
- CI 48269860621 on 5c0b4b5f green: stamp enforcement 5 s, rust tests 71 s (485 run, 1 skipped), client linux 5, ui linux 1, client asan 4, ui asan 2; counted 88 s of 105, whole 135 s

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
- 2026-12-09 stamp-test: a stand-in for top after the two real stamps; the other seven ends sampled the load for a second each
- 2026-12-09 stamp-test: the waits for a quiet host sample 0.05 s, not 0.2 s
