---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - frames_judge's window reasons, frames_gates, frames_held, frames_checked, frames_unsynced_gates, frames_p50 and frames_reported_on_work's worker-job row live in the harness, called by frames.sh through `harness frames judge` until S7
  - one reader of the client's report lines serves frames, trial/logs.rs and timing.rs, with a PILLARS.md Agreements row; window-smoke's client log is read through it
  - measure-test.sh's frames_judged and frames_unsynced_gates cases are unit tests, mapped one by one in Evidence; capi's builds_report_line_matches_frames_judge and its Agreements row are repointed to the harness reader
  - the functions are gone from frames.sh and their cases from measure-test.sh; check, analysis, test (with the measurement glue step's time) and dev-proc check pass
---

# task/harness-frames-judge

## Purpose
harness-process S5: the frame runs' judgement moves from frames.sh into the harness, with one reader of the client's report lines shared with trial/logs.rs and timing.rs.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
