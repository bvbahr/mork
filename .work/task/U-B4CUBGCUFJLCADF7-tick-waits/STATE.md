---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - every scenario that holds the tick budget (server/tests/support assert_tick_budget's callers) also holds load_overruns to zero, or names why it cannot and what bounds it instead
  - the decision that carries the tick budget (D-CBCY4M2MH23FPM7A) says the waits are bounded by load_overruns, with refs to the code
  - CI (linux, windows) is green
---

# task/tick-waits

## Purpose
The owner's call (overarching-4 sheet, tick-wait-bound = judge-overruns): the tick budget is judged on the sim thread's CPU time, so the sim's own waits (an unbuilt chunk, the desk's lock) are bounded only by load_overruns and missed_ticks; the budget scenarios hold load_overruns to zero.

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
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
