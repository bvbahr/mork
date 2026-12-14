---
phase: execute
parent: U-MTZREF7D7WPMUOWO
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - scenario-world records MorkBuildCounts and Builds bytes per tick for two players building under rtt-100, and its verdict rejects a run with no predicted build in the timed window
  - A frame run (frame-eyes' builder, or frame-walk given the builder's script) records frame time with overlay jobs charged while building under rtt-100
  - Each is runnable from one commit on the measuring host through the harness run table, with the exact commands in STATE
---

# task/predict-build-measure

## Purpose
Make predict-build's step 4 measurable: the measured runs on the reference machine record, from one commit under rtt-100 with two players building, MorkBuildCounts, Builds bytes per tick, tick time and frame time with overlay jobs charged, and reject a run with no predicted build in its timed window.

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
