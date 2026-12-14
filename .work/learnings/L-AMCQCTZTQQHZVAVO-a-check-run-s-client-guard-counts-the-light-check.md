---
date: 2026-12-14
read_if:
  - you change a check run's viewpoints, its check_settle_frames or its guards
  - a check run times out under a software renderer
refs:
  - tools/harness/src/run/frame_run.rs#compute_guards
  - tools/harness/src/run/guards.rs#SLOWEST_DRAWN_FRAME
---

# L-AMCQCTZTQQHZVAVO A check run's client guard counts the light check's settle frames per viewpoint, since a software-drawn check frame can take about 190 ms

## Observation
Under a software renderer one checked frame reached about 190 ms (`frame-interval [wall]` max) in harness-frame-checks' local runs, and the light check waits a fixed number of settled frames at each viewpoint.

## Why it matters
A guard built from the camera path's travel and holds alone undercounts a checked run and ends a healthy one as a timeout, so the settle span comes from view.json's `check_settle_frames` times the slowest drawn frame, per viewpoint.
