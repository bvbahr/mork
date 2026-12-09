---
phase: execute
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
ui-screen.sh (the other frame run with the same order), test.sh's use of `budget_stamp_end`, stamp-test.sh.
Out: play.sh and bench.sh, which judge no void; the rust-tests stamp inside test.sh, which the suite's own
verdict covers; the trial driver itself.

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
CI on the branch; then the lead's review.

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
