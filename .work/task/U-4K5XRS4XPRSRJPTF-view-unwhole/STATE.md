---
phase: initialize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'TODO: observable outcome that proves this unit is done'
---

# task/view-unwhole

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-6ABBTLP6ZIG22BS7 A view not whole as its window closes is a limit of the view trial, not a void

### Why
A view rung run whose view is not whole as its measured window closes ("not whole at close") is void by frames_judge (scripts/frames.sh), so a view too far for the machine to keep whole ends the view trial void after three, not as a limit. The join cap already reads the analogous case, a window that never opened, as a limit (`capped-join`, verdict.rs `join_capped`).

### Notes
task/trial-driver. Not seen yet: the reference machine's four view trials (9 rung runs each, to 192 m) had no void rung run. If a trial shows it at the top rungs, judge it as the join cap is judged (tools/harness/src/trial/rung.rs), by the void rule alone: only where the run's own gate finds no other reason.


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
- 2026-12-11 initialized
