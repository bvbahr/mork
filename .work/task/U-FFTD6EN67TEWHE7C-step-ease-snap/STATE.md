---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - The cause is named in DESIGN.md with evidence from the code and a reproduction
  - A test written first, seen to fail on main, shows the own view's height over a walked step never moves back toward the lower step during the ease (under prediction and its reconciliation)
  - The fix makes that test pass; check, analysis and timeout 10m mise run test pass on the branch tip
  - The owner judges the step ease smooth in single-player
---

# task/step-ease-snap

## Purpose
The owner's playtest of main in single-player (2026-12-15): walking up a step, the view's ease does not ease: it rises, jumps back for one frame to almost the start, then back to the higher step. Find why and make the step ease smooth (D-BWD3ZZNLOFHRNKOO)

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
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
