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
Make the windowed client tell a run for play by whether --ticks was given, as launch.h and L-YRNJK3TXR3K7JSKU say, not by its value, so --ticks 0 leaves the count to the content and is a scenario's run.

## Scope
In: Options.ticks_given, options_for_play, the measured-window refusal of --ticks in window_main.c, launch.h's comments, a window-play.sh check of --ticks 0 --viewpoint-shots without --shot.
The windowed client flushes its camera and viewpoint-shot lines, as visit_log and report do, so a script reads them from a client it ends by signal.
Out: the meaning of the tick count itself (visit_ticks keeps 0 as the content's count); the headless client, which has no run for play.

## Context & constraints
Based on merge/batch5 (the readable-font merge reworks window_main.c). The flag-given pattern is the one --pitch and --actors use (pitch_given, actors_given).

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
CI on task/ticks-given; then the lead's review.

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
- 2026-12-09 CI 48228145793 failed in window play: the shot and camera lines sat unflushed in a client ended by signal; flushed as visit_log does
