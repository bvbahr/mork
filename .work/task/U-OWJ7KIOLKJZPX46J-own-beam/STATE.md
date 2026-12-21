---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - on the impaired link, choosing the flashlight or the glowstick lights the player's own surroundings without waiting for the server, and the own beam points where the player looks
  - a choice the server refuses is taken back, and other players still see only what the server says
  - the owner judges it on the impaired server
  - The design answers D-HAFDQYA55JPRKLSW's reason, that a predicted light must not light ground the server has not put the player near, and the reviewer judges it before code
---

# task/own-beam

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-PHRXRN2O2TTOZLF6 Your flashlight answers at once on a slow link

### Why
On the impaired server the owner found looking and walking good, "other than the '2' flashlight is pretty distinct in its latency" (ladder-play, own-feel, 2026-12-21). The own light is the server's: the choice of slot 2 travels up as an input and the light comes back in the actors' word, and the beam then points where the server last heard the player look, while the view and the walk are shown at once. The comment does not say whether the switch or the trailing beam is what shows; both have the same cause.

### Done-when
- on the impaired link, choosing the flashlight or the glowstick lights the player's own surroundings without waiting for the server, and the own beam points where the player looks
- a choice the server refuses is taken back, and other players still see only what the server says
- the owner judges it on the impaired server

### Notes
- D-HAFDQYA55JPRKLSW leaves a predicted light as a question for the owner, who has now raised it. That decision's reason stands to be answered in the design: a predicted light must not light ground the server has not put the player near.
- Reads: capi/src/remotes.rs `show_own`, core/src/predict.rs, client/src/carried.c, client/src/beams.c, D-TKTNTXRXZDPJEZTA (how a hand choice travels).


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
