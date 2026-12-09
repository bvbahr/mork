---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - A window run for play (no --shot, no --ticks) starts in the player's eyes; the content's fly-through runs only in scenario or shot runs, behind a flag that a test exercises
  - CI green on the branch, with the drawn scenarios' shots unchanged
  - The owner confirms in play
---

# task/play-in-eyes

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-KXSFEIW642UCFZTV Play starts in the player's eyes, not on the camera path

### Why
The owner, in the LAN demo: a join starts in the camera fly-through until a walk key is pressed.

### Notes
- Open-ended play is on main (task/keys-stop: client/src/visit.c, client/src/window_main.c#for_play). Left: start play in the player's eyes, and keep the fly-through behind a scenario or shot flag.
- B-POK4PYL5G3AJ7QF2 (free-fly camera) is related.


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
