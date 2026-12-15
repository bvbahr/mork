---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - 'A walking key held through a focus loss stops walking: every held walk key is let go on SAPP_EVENTTYPE_UNFOCUSED in every windowed run, with a test'
---

# task/focus-release

## Purpose
Keys held through a focus loss no longer stay held

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-GNGCRCL62SKUF27Q Keys held when the window loses focus stay held

### Why
No key-up arrives after a focus loss, so a walk key held through alt-tab keeps walking; pointer lock makes alt-tab mid-walk likelier (task/mouse-look's review).

### Notes
The window already hears the focus loss, where it frees the pointer (`SAPP_EVENTTYPE_UNFOCUSED`, client/src/window_main.c#pointer_event, a run for play only); letting go of every walking key there, in every windowed run, is the likely fix (client/src/window_main.c#walk_event, client/src/walk.h#walk_key).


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
