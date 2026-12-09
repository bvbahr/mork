---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - a run is for play when --ticks was not given, whatever its value; --ticks 0 leaves the count to the content and is not a run for play
  - a test covers --ticks 0 --viewpoint-shots DIR without --shot
  - launch.h, L-YRNJK3TXR3K7JSKU and the code agree
  - CI green
---

# task/ticks-given

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-LPMXVNY3QBJT4WVY Tell an omitted --ticks from --ticks 0

### Why
options_for_play (client/src/launch.c) tells a run for play by the value of ticks, so --ticks 0, which launch.h says leaves the count to the content, selects play: the player's eyes, a visit that stays, and --viewpoint-shots refused with a message asking for --ticks. The rule as documented (launch.h, L-YRNJK3TXR3K7JSKU) is whether --ticks was given.

### Notes
- Overarching review 8, finding 3.
- Track whether the flag was given for options_for_play; keep 0's content-count meaning in visit_ticks; cover --ticks 0 --viewpoint-shots DIR without --shot in window-smoke or window-play.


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
