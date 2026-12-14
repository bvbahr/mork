---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'the harness has a window module: Xvfb on -displayfd read through a pipe and reaped by the supervisor, MORK_DISPLAY woken with xset and refused asleep, the render path, xrandr display mode and refresh, the gpus-at-launch line, window-close and the no-assets folder'
  - window-play reads ticks and tick rate from the compiled set's JSON with serde_json and its profile through profile.rs in-process; window-smoke's client log is read through trial/logs.rs
  - scripts/window-smoke.sh, scripts/window-play.sh and env.sh's window_close are gone and every reference repointed; PILLARS.md's capi-profile Agreements row is proved by window-play; guards are derived from content per Q4
  - unit tests cover the xrandr and display-line readers and the render path's text; the suite's window-without-assets and window-play drawn steps are green; check, analysis and the suite pass, and the measured suite stays within 151 s
---

# task/harness-window

## Purpose
harness-process step S3: the windowed client in the harness, and window-smoke and window-play moved onto it (PLAN.md S3).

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
