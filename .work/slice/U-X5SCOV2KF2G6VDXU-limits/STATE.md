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
In: four fixtures (actors, view distance, players, edits), each ramping one dimension until a D-CBCY4M2MH23FPM7A budget breaks; the steady window, p95 and the `window:` line in the client and core; one report (JSON and a Markdown table, side by side by `compare`); packaging as bundle-run entries for deploy and as an archive the owner runs by hand on Linux; the display recorded in the render path (DESIGN.md).
Out: the UI fixture (owner call C5); Windows (C4); new budgets (none set here; the GPU and memory ones wait on the reference-machine unit's gpu-memory call); a players-times-edits fixture; the standing frame scenario's own window (backlog).

## Context & constraints
- Builds on task/reference-machine (deploy's locks, the `power` stamp part); merges main after that lands. Drawn fixtures on britkab2 wait on its display call.
- The driver is harness code, so it goes in harness-language's crate after its step 1 (C1); the step runs stay the shell runs until its step 2.
- Measurement rules reused, not re-implemented: the stamp, budget.sh's quiet, wait and powersave rules, frames_run's gates.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Held for the owner: calls C1 to C6 in DESIGN.md, Fable-checked by the lead before they go on a dert sheet. Then the slice's tasks in DESIGN.md's order: instruments and players-scenario at once; the driver after harness-language step 1.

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
- 2026-12-09 DESIGN.md: four fixtures over today's step runs, the steady window, one report, the bundle by deploy and by hand; six owner calls
