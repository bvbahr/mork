---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - a suite step closes a played window the way a player does (the window's close, not a signal) and checks the server counts the session clean, through mork_core_shutdown's goodbye
  - the step fails on a client whose goodbye on close is removed (checked once, by hand, on a scratch copy; say how in Evidence)
  - CI green
---

# task/window-clean-end

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-VUU7HO4NMVDLHYDB A played window ends clean only by closing it, and no test holds that clean end

### Why
A played window has no in-game quit, only closing the window, which ends clean through mork_core_shutdown's goodbye. No test holds that clean end: window-play.sh ends its client by a signal, which the server counts lost. A regression in the goodbye on close would pass the suite.

### Notes
- From task/keys-stop (U-2R7UII7LT5VR4EKM).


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
