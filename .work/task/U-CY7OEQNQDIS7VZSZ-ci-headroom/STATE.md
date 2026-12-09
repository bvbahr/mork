---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - The per-step times of main's green CI runs since CI_TEST_BUDGET_SECONDS was set (ca0c3bd1) are tabulated here, about 5 runs including 48260931457 and 48265197965, naming the counted steps that grew
  - Two CI runs of task/ci-headroom are green, their "the suite but its drawn steps took" line about 95 s or less on a typical runner and under the 105 s budget on a slow one; the rust step's remaining swing with the runner is tracked by the Harvest's backlog line (re-scoped by the lead after review)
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
Done on the branch, left in execute for the lead: review, merge, then finalize with the Harvest.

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
- stamp-test, traced locally (bash -x with timestamps): seven of its stamp ends besides the two real ones each ran top over half a second of its frames (`load`, stamp.sh), a little over half a second an end, and its waits for a quiet host took nine samples of 0.2 s each (eleven in main's form since measure-gate, counted by a stand-in for sleep). 317a7ead gives the seven a stand-in for top; ea6f0193 samples 0.05 s. Locally, on a host at load 7-20, 14.8 s became 9.1-9.5 s.
- The rust tests, run locally at four threads (as CI's runner has) with per-test times: 89.6 s wall for about 350 s of test time, so the step is bound by the sum of its tests' times over four threads, not by one long test; the longest are the view distance walked (40 s), the two roof scenarios (31-33 s) and the eight-player scenarios (13-20 s), each paced by the server's ticks.
- After merging main (de54ae44: measure-gate and prune-proof, a larger stamp-test and one more Rust test), against main's 48271141945 (280b94c3, batch43): stamp enforcement 14 s, rust tests 76 s (486 run, 1 skipped), client linux 4, ui linux 1, client asan 5, ui asan 2; counted 102 s of 105, whole 142 s.
- CI 48274027087 on 4ae2c0c5 (the merge) green, a slow runner: stamp enforcement 7 s, rust tests 77 s (486 run, 1 skipped), client linux 5, ui linux 1, client asan 5, ui asan 2; counted 97 s of 105, whole 142 s.
- CI 48276196534 on 9721e7df green, a typical runner: stamp enforcement 5 s, rust tests 70 s (486 run, 1 skipped), client linux 4, ui linux 1, client asan 5, ui asan 2, prune builds 1; counted 88 s of 105, whole 130 s.
- (Before the merge, 48269860621 on ea6f0193 read 88 s and 48271304006 on a4ba5a2d 98 s, rust 78 s.)
- Against the criteria:
  1. The table above: stamp enforcement grew (8 to 11-13 s, 14 s on main since measure-gate); the rust tests swing with the runner; the rest held.
  2. Both runs green: 88 s on a typical runner (rust 70 s), 95 or under as re-scoped; 97 s on a slow one (rust 77 s), under the 105 s budget but over 95, as the pre-merge 98 s (rust 78 s) was. Stamp enforcement went from 14 s on main to 5-7 s: it gave back 7-9 s, the rust step's swing of 67-78 s takes the rest, and the Harvest's backlog line tracks it.
  3. No test lost: 486 run and 1 skipped in both, as in main's 48271141945; the same suite steps ran; stamp-test's cases are all still there, the seven ends reading a stand-in's frame of top where they read the machine's.
  4. mise.toml is untouched: CI_TEST_BUDGET_SECONDS is 105.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: CI's rust tests step swings 67-78 s with the runner and is bound by the sum of its tests' times over the runner's four threads (about 350 s of tests, most paced by the server's ticks: the view distance walked 40 s, the two roof scenarios 31-33 s, the eight-player scenarios 13-20 s), so on the slowest runners the counted suite still reads about 97-98 s of 105 (task/ci-headroom, CI 48274027087 and 48271304006); the next suite growth there needs cheaper tick-paced scenarios, or one that cannot fit moved to a named run as D-4DCUEZRCVRYPM5K4 allows.
- [x] learning: stamp.sh's `load` runs top over half a second of frames, a little over half a second a stamp begin or end (about 0.6 s each in stamp-test, locally and on CI), so a test of what a stamp end does reads a stand-in for top and keeps the machine's own load to the one real stamp it needs (scripts/stamp-test.sh, task/ci-headroom).
- [x] perf: CI's counted suite steps from 102 s on main's 48271141945 to 88 s on a typical runner (48276196534) and 97 s on a slow one (48274027087); stamp enforcement 14 s to 5-7 s.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 stamp-test: a stand-in for top after the two real stamps; the other seven ends sampled the load for a second each
- 2026-12-09 stamp-test: the waits for a quiet host sample 0.05 s, not 0.2 s
- 2026-12-09 merged origin/main (de54ae44): main's run_waited and gated_wait with the 0.05 s sample; stamp-test's two comments on the load sample made one
- 2026-12-09 review fixes: criterion 2 re-scoped, the wait count, the learning's figure
- 2026-12-09 evidence replaced with the post-merge runs 48274027087 and 48276196534 against main's 48271141945
- 2026-12-09 harvested: backlog B-VOT7 (the tick-paced rust scenarios), a learning on the stamp's load sample. perf: CI's counted suite 102 s to 88 s typical and 97 s slow; stamp enforcement 14 s to 5-7 s
- 2026-12-09 phase execute → finalize
