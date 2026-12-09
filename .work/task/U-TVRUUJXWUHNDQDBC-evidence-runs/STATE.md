---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - coder agent (drive)
created: 2026-12-09
success_criteria:
  - 'Whether a run measures comes from one place, budget.sh#budget_run_measures: one of bundle-run.sh''s measurements, not drawn in software; frames_wait, frames_verdict and bundle-run.sh''s lock all ask it, and no caller decides it from MORK_DISPLAY alone'
  - scripts/stamp-test.sh passes with an evidence frame run (doll-close) on a loaded host that is not void and fails by its own gate or client, and a measured frame run on the same load that stays void; with frames_verdict reverted to the display test the evidence cases fail
  - A software frame run under deploy takes the target lock without the wait (budget_lock_exclusive), as budget_run_measures says no for MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY (stamp-test's measures cases)
  - CI (ci.yml) green on task/evidence-runs
  - '`mise run deploy evidence-runs doll-close` on the reference machine ends without a void verdict and without a wait for quiet'
---

# task/evidence-runs

## Purpose
An evidence frame run (doll-close) is neither waited for nor judged void: whether a run measures is the run's, told by one answer, not its caller's display.

## Scope
In: budget.sh (budget_run_measures), frames.sh (frames_wait, frames_verdict), bundle-run.sh's lock, stamp-test.sh, their comments.
Out: world.sh and bench (always measurements, unchanged); the limits slice's DESIGN.md and the records (Harvest lines for the lead).

## Context & constraints
The measurements list in bundle-run.sh already names the runs that measure, and deploy.sh asks it (`bundle-run.sh --measurements`); MORK_MEASURE_LOCK cannot tell them apart under deploy, as both a measurement and evidence hold it exclusively there. frames_run's callers (frame, frame-unsynced and the view trial's rungs, crowd and the actors trial's rungs, dig, doll-close, ui-screen) all name their run as bundle-run.sh does; pitch and window-play do not use frames_run's verdict.

### Origin
Promoted from backlog: B-N7MC2NFCUIOBNE52 Evidence frame runs are neither waited for nor judged void

### Why
doll-close is evidence, not a measurement (bundle-run.sh's measurements list leaves it out), yet frames_run on a real display judges it void by load (scripts/frames.sh#frames_verdict): frames_run takes whether the run measures from its caller's display, not from the run. So an evidence run is not waited for (task/deploy-lock) but can still be voided.

### Notes
frames_run is told whether its run measures (the measurements list, or an argument), so evidence runs are neither waited for nor judged; a software frame run under deploy, which waits today, follows the same answer.


## Next
CI on the branch, then the deploy of doll-close on the reference machine.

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
