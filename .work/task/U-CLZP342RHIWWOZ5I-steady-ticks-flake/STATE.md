---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the cause of steady_ticks' '3 builds ignored' failure is found and shown from the code
  - the test fails only on a real regression, with the cause fixed in the test or the code, not by retrying or loosening
  - CI green
---

# task/steady-ticks-flake

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-7O3VHXL2FPJVOL7R allocation's steady_ticks test flaked on CI with builds ignored

### Why
server/tests/allocation.rs:241 failed on CI 48170350947 (task/naming-calls-2, no behaviour change) with "4 breaks and 0 placings applied, 3 builds ignored"; it passes on main 7a9e076. A flaky test teaches readers to rerun instead of reading the failure.

### Notes
- Likely the scripted client's builds racing its hold, not a visit (that client has none). From task/keys-stop (U-2R7UII7LT5VR4EKM).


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
