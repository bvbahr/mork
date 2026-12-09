---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'A design the owner approves: the fixtures, the dimensions each ramps, the KPIs and their one report format, how a run is packaged so the owner can run it on any machine, and how it reuses frames.sh, crowd.sh, bench.sh, bundle.sh and stamp.sh rather than adding a second way'
  - The fixtures run from a bundle on britkab2 (mise run deploy) and on a machine the owner runs by hand, each producing the report with its stamp (D-RD4M4XKIL3AKTVZI)
  - A first report from britkab2 and one from the owner's machine, side by side
---

# slice/limits

## Purpose
Owner, 2026-12-09: fixtures that test mork's limits, run on the reference machine and on the owner's own machine, measuring every KPI: frame time, fps, p50/p95/p99, tick time, load, memory, bandwidth. Each fixture ramps one dimension (actors, players, view distance, edits, UI work) until a budget breaks, so the result is where the limit is on that machine, not only pass or fail.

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
