---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - play.sh given a shot path with no MORK_DISPLAY exits 2 before it stamps or starts a server, with the frame runs' wording, unless MORK_SOFTWARE_RENDER=1 asks for a software run; the frame runs, ui-screen and play.sh refuse through one helper in env.sh
  - shot is in bundle-run.sh's drawn list, so budget_run_measures answers "does not measure" for a shot with no MORK_DISPLAY and MORK_SOFTWARE_RENDER=1, and "measures" for a shot on a display; stamp-test.sh holds both
  - A software shot still writes a complete stamp naming its render path, as a software frame run does, so deploy's verify-folder over --measurements holds for it unchanged
  - No caller of play.sh or of the shot run (mise tasks, CI, scripts) runs a shot with no display without asking for software
  - CI (linux, windows) is green on the branch
---

# task/shot-display

## Purpose
A shot drawn with no display is drawn in software, yet counted as a measurement. D-NBONQOCRU2UWE2FN settles it: a drawing measurement runs on a real display unless a software run is asked for by name, so the shot joins the frame runs' rule.

## Scope
In: scripts/play.sh's refusal, bundle-run.sh's drawn list, one display check in env.sh shared by frames.sh, ui-screen.sh and play.sh, the stamp-test cases, comments that name where software is asked for.
Out: frames.sh's asset refusal lines (task/unpack-once changes them); play without a shot, which measures nothing.

## Context & constraints
budget_run_measures (scripts/budget.sh) already answers "does not measure" for a drawn measurement under MORK_SOFTWARE_RENDER=1 with no MORK_DISPLAY; it only needs shot in the drawn list. play.sh's shot calls window_client, which falls back to Xvfb without MORK_DISPLAY, and stamps the run with the render path either way.

### Origin
Promoted from backlog: B-U3GCQ3S5BU3KTJ2W A shot with no display is drawn in software yet counts as a measurement

### Why
shot without MORK_DISPLAY draws under a virtual X server (play.sh), a software rasteriser, yet counts as a measurement: budget_run_measures (scripts/budget.sh) says yes, it waits for quiet, and deploy verifies its stamp. It is not in bundle-run.sh's drawn list, as it does not read MORK_SOFTWARE_RENDER.

### Notes
- From task/evidence-runs. Decide whether a shot with no display is refused or is not a measurement.
- Settled by D-NBONQOCRU2UWE2FN (a drawing measurement runs on a real display unless a software run is asked for by name; its Context names this defect), so not the owner's: shot joins bundle-run.sh's drawn list, and play.sh refuses a shot with no MORK_DISPLAY unless MORK_SOFTWARE_RENDER=1, as frames.sh does; a software shot then measures nothing (budget_run_measures). Fable-checked.


## Next
CI on the branch; then the lead's review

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
- 2026-12-09 display_needed in env.sh: frames.sh, ui-screen.sh and play.sh's shot refuse through it; shot in bundle-run.sh's drawn list; stamp-test cases (local run green; reverting the drawn entry or play.sh's refusal fails them)
