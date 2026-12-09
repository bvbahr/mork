---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - coder agent (drive)
created: 2026-12-09
success_criteria:
  - 'Whether a run measures comes from one place, budget.sh#budget_run_measures: one of bundle-run.sh''s measurements and, when it draws (bundle-run.sh''s drawn), not drawn in software; a name bundle-run.sh does not know ends the caller; frames_wait, frames_verdict and bundle-run.sh''s lock all ask it, and no caller decides it from MORK_DISPLAY alone'
  - scripts/stamp-test.sh passes with an evidence frame run (doll-close) on a loaded host that is not void and fails by its own gate or client, and a measured frame run on the same load that stays void; with frames_verdict reverted to the display test the evidence cases fail
  - A software frame run under deploy takes the target lock without the wait (budget_lock_exclusive), as budget_run_measures says no for a drawn measurement with MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY, while bench, world and shot still measure there; frames_wait waits for a measurement on a real display and not for evidence or a software run (stamp-test's measures and frames_waited cases)
  - CI (ci.yml) green on task/evidence-runs
  - '`mise run deploy evidence-runs doll-close` on the reference machine ends without a void verdict and without a wait for quiet'
---

# task/evidence-runs

## Purpose
An evidence frame run (doll-close) is neither waited for nor judged void: whether a run measures is the run's, told by one answer, not its caller's display.

## Scope
In: budget.sh (budget_run_measures), frames.sh (frames_wait, frames_verdict), bundle-run.sh's lock and its drawn list, stamp-test.sh, their comments.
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
The lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: budget.sh#budget_run_measures is the one answer; frames_wait, frames_verdict and bundle-run.sh's lock call it; rg finds no other MORK_DISPLAY test deciding wait or verdict (frames_gates' display test judges the refresh, not whether the run measures) (11cc3229)
- criterion 2: scripts/stamp-test.sh exit 0 on rob1 under flock -s (29 s): doll-close on busy.stamp (7.04 % against 7 %) exits 1 by its gate and 124 by its client, never 3; frame on the same stamp exits 3. Negative control: frames_verdict reverted to [ -n MORK_DISPLAY ] fails the 3 evidence cases (exit 3, said void)
- criterion 3: stamp-test's measures cases: frame and doll-close with MORK_SOFTWARE_RENDER=1 and no MORK_DISPLAY read as not measuring, so bundle-run.sh takes budget_lock_exclusive for them; frame on :0, crowd on :0 with the software ask, and bench read as measuring; doll-close, pitch and client-test do not
- criterion 1 (review): budget_run_measures asks bundle-run.sh --list (exit 2 for an unknown name), --measurements and --drawn (frame frame-unsynced crowd dig ui-screen: the measurements that read MORK_SOFTWARE_RENDER through frames.sh); grep -qxF throughout
- criterion 2 (review): stamp-test exit 0 under flock -s after the review's changes and the merge of origin/main
- criterion 3 (review): stamp-test's measures cases: bench, world and shot with MORK_SOFTWARE_RENDER=1 and no display measure, frames (unknown) exits 2. Negative control: the drawn clause replaced by false fails bench, world and shot. frames_waited cases (TEST_OTHERS_PERCENT=-1, no lock): doll-close on :0 starts, frame on :0 is void, frame in software starts. Negative control: frames_wait reverted to [ -z MORK_DISPLAY ] || budget_run_wait fails the doll-close case (exit 3, not 0). bundle-run.sh's own branch has no test of its own: it calls the same budget_run_measures
- criterion 5: mise run deploy evidence-runs doll-close on britkab2, exit 0, 30 s start to logs back: no wait for quiet, no void and no judged lines (others 0.6 %, 4 of 603 GPU frames untimed); logs in /home/agent1/scratch/mork/build/eaff5c0b77d3/deploy/evidence-runs-11cc32297e/doll-close. The first attempt stopped at 'no unpacked assets'; mork-assets unpack under flock -s, then it ran. This is consistent with the fix but does not prove it: the target was quiet, and the old frames_wait skipped the wait under deploy too (the lock held exclusively). The review's changes leave bundle-run.sh's answer for doll-close as it was (not a measurement), so no redeploy
- criterion 4: CI run 48245036653 (ci.yml on task/evidence-runs, 11cc3229) green, linux and windows; its Scenarios step drew doll-close and crowd 30 in software
- criterion 4 (review): CI run 48247257064 (ci.yml on task/evidence-runs, ba0df704, after the merge of origin/main) green, linux and windows

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-I3IQ65MTM54VNXKW Consequences, line 36: its opening clause, up to the first semicolon, "Frame runs on a real display, ui-screen among them (judged as a frame run is, frames_verdict), and world.sh are void on load, an unverified stamp and, when measured, a governor other than powersave (budget.sh)" becomes "Frame runs that measure (budget.sh#budget_run_measures: one of bundle-run.sh's measurements and, when it draws, not drawn in software), ui-screen among them (judged as a frame run is, frames_verdict), and world.sh are void on load, an unverified stamp and, when measured, a governor other than powersave (budget.sh), while evidence runs (doll-close, pitch) and software frame runs are neither waited for nor judged"; the rest of the bullet stays. Add scripts/budget.sh#budget_run_measures to its refs.
- [x] decision: D-4DCUEZRCVRYPM5K4 refs gain scripts/budget.sh#budget_run_measures, and its last Consequence then ends: a run there that measures nothing (budget_run_measures) takes the lock exclusively without the wait and is never void.
- [x] decision: the limits slice's DESIGN.md, Measurement validity, line 278: "**Void, in the rung run, for every frame run and for world.sh.**" becomes "**Void, in the rung run, for every frame run that measures (budget_run_measures) and for world.sh.**"; and line 341: "B-AHDLGENGYCIIONZC (every frame run and world.sh)" becomes "B-AHDLGENGYCIIONZC (every frame run that measures and world.sh)".
- [x] backlog: B-AHDLGENGYCIIONZC's Why opens "Frame runs on a real display and world.sh are now void on load"; it becomes "Frame runs that measure (scripts/budget.sh#budget_run_measures) and world.sh are now void on load", the rest unchanged.
- [x] backlog: shot without MORK_DISPLAY draws under a virtual X server (play.sh), a software rasteriser, yet counts as a measurement: budget_run_measures says yes, it waits for quiet, and deploy verifies its stamp. It is not in bundle-run.sh's drawn list, as it does not read MORK_SOFTWARE_RENDER; decide whether a shot with no display is refused or is not a measurement.
- [x] learning: A test stamp with the live machine's ticks judges the test host's load: stamp-test's frame cases ran the live stamp against a 100 % limit and went void when rob1's others reached 104 %; judged cases use stamps with fixed ticks (judged_stamp).
- [x] learning: perf: scripts/stamp-test.sh takes 29 s wall (5.4 s user) on rob1 under load, with the new cases; doll-close's deploy takes 30 s start to logs back on britkab2 once built and unpacked.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 harvested: D-I3IQ, D-4DCU, limits DESIGN, B-AHDL; learning L-EDMZOHMXVC3V3ADM; backlog B-U3GCQ3S5BU3KTJ2W (needs owner). perf: stamp-test.sh 29 s wall (5.4 s user) on rob1 under load; doll-close's deploy 30 s on britkab2 once built
- 2026-12-09 phase execute → finalize
