---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - 'world.sh, frame runs (frames_run) and ui-screen.sh end their stamp through budget_stamp_end: a governor or power line that changed during the run leaves the stamp ended and the run void (exit 3), never exit 1 before the verdict'
  - 'frames_run judges void before any frames_fail gate and before its client''s or server''s failure: a window that closed short, or a stamp that does not hold, is void even when a frame gate fails or the client failed; a run that holds still fails by its gate'
  - 'genuine instrument failures stay failures: a stamp the run itself leaves unable to end fails the run, with its own status when it failed already and 1 otherwise; a missing window or reported line fails a run that counts'
  - 'stamp-test.sh covers each: a changed power reading (headless and frame run), a short window that also fails a frame gate, a client that failed on a changed power line, and the instrument-failure exits'
  - stamp-test.sh passes locally and CI (ci.yml linux and windows) is green on the branch
---

# task/void-rung

## Purpose
A void rung run must read as void, so the trial driver retries it, and never as failed, which stops the
trial: the stamp's end and every gate on the run's figures come after the void verdict.

## Scope
In: scripts/budget.sh's `budget_stamp_end` (an optional client log, for headless runs; it ends the run on
an instrument failure), world.sh, frames.sh (`frames_run` split into `frames_judge` and `frames_gates`),
ui-screen.sh (the other frame run with the same order; the server's end shared as `frames_server_end`),
test.sh's use of `budget_stamp_end`, the rust-tests stamp inside test.sh included, stamp-test.sh.
Out: play.sh and bench.sh, which judge no void; the trial driver itself.

## Context & constraints
The void rule's one home is budget.sh (slice/limits DESIGN.md, Measurement validity; D-4DCUEZRCVRYPM5K4).
`stamp.sh end` records a governor or power line that changed as unknown and exits 1; `budget_stamp_end`
already tolerated that for the suite. Every stamp end samples the machine's load (about 1 s), so the
stamp-test cases for frames_judge end already-ended stamps through a stand-in stamp.sh, keeping the suite
lean.

### Origin
Promoted from backlog: B-XLIBCHOKPISBWMRN A void trial rung is reported void, not failed: the stamp's end and frame gates come after the verdict

### Why
A void trial rung tells the driver to retry; a failed one tells it to stop (slice/limits DESIGN.md, the void verdict). world.sh:34 and frames.sh:238 call `stamp.sh end` under `set -e`, so a governor or power line that changed during the run exits 1 before the verdict, and frames.sh's timing gates fail before its void check: a broken measurement reads as a broken workload.

### Notes
- Overarching review 10, finding 1. End the stamp through `budget_stamp_end`, as test.sh does, and judge void before any `frames_fail` gate; cover both (a changed power reading; a short window that also fails a frame gate) in stamp-test.sh. Keep genuine instrument failures distinct.
- Line numbers checked against main at 73f370ad: still world.sh:34 and frames.sh:238; ui-screen.sh:63 had the same order and is fixed with them.


## Next
The lead's merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criteria 1-3: world.sh, frames.sh (frames_judge) and ui-screen.sh end their stamp with budget_stamp_end, which tolerates the machine's unknown governor or power and exits on any other failure (the run's status, else 1); frames_judge judges void (frames_verdict) before the client's or server's status and before frames_gates
- criterion 4: stamp-test.sh, run locally on rob1, exit 0 in 14 s under load ~11 (11.6 s before on main): new cases a headless run whose power changed (ends), a failed run whose stamp another script began (exits 100), and frames_judge on a frame run that holds and fails a gate (exit 1), whose power changed and fails a gate (3), whose window closed short and fails a gate (3), whose power changed and client failed (3), that holds and whose client failed (124)
- the test bites: with frames_gates moved before frames_verdict in frames_judge, stamp-test.sh fails both void-over-gate cases (exited 1, not 3); shellcheck -x clean on every executable script
- criterion 5: CI run 48237381903 on 19d5b836 green, linux (check, test with stamp-test.sh, scenarios) and windows
- review fixes: second mutation, the client's status exit put before frames_verdict in frames_judge, fails 'power changed, client failed' and 'window closed short, client failed' (exited 124, not 3); third, the window reasons read only after a client that passed (the guard S1 dropped), fails 'window closed short, client failed'; stamp-test.sh passes in 18 s under load ~19; shellcheck clean
- review fixes, criterion 5: CI run 48239358170 on 95386123 green, linux (check, test with stamp-test.sh, scenarios) and windows

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf: no runtime surface. stamp-test.sh gains 8 cases; one ends a real stamp (one load sample, about 1 s), the frame cases end through a stand-in and sample nothing: 14 s against 11.6 s on rob1, both under load ~11, so not a quiet-host figure, inside the build host's 120 s suite (D-4DCUEZRCVRYPM5K4). A failed frame run now takes one stamp end (about 1 s) longer.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 budget_stamp_end gains a headless form and ends the run on an instrument failure; frames_run split into frames_judge and frames_gates; ui-screen.sh takes the same order
- 2026-12-09 review fixes: the rust-tests stamp ends through budget_stamp_end; window reasons void a run whose client failed; frames_server_end shared by frames_run and ui-screen.sh; world.sh prints its log before the stamp ends; header comments
- 2026-12-09 phase execute → finalize
