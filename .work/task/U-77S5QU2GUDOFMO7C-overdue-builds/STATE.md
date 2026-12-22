---
phase: execute
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - A client that stalls and then sends the inputs it owed, builds among them, gets every build it could have had pending judged by the build rules, none refused for a full queue; a test shows the loss before the change
  - The queue's room follows from declared limits, is allocated up front, and a client that sends more than that is still refused
  - A build lost with a refused input is counted apart on the server, beside the denied and stalled ones
---

# task/overdue-builds

## Purpose
A player whose link hiccups while they build must not lose the blocks they placed: the horde's nights are played over poor links, and barricades are built in a hurry.

## Scope
In: the room of a player's input queue, what is refused from it, and the server's count of builds refused with their input.
Out: how builds are judged, one build a tick, a stalled player's builds (dropped and counted, as decided), the lead window, the wire, and the client's prediction.

## Context & constraints
D-WOOMKLKSYA4SIZUH holds: overdue inputs fold into one, an input that builds keeps its place, one build applies a tick, lateness is counted on arrival. Only its size of the queue changes, and the record is amended with it. The client holds at most `MAX_PREDICTED_BUILDS` builds pending (`core/src/predict.rs`), which bounds what an honest client can owe. Pools are sized from declared capacities and frozen (D-PSG42SGCEEZ762OS). slice/tiers' held branches edit `server/src/sim.rs` too, so keep the change there small.

### Origin
Promoted from backlog: B-JJEYQYX6YGNPH5B3 Builds that ride an input the server does not apply: room for overdue ones, and lost ones counted

### Why
A client that falls behind and then catches up sends a burst of overdue inputs; one that carries a build keeps its place, but the player's queue has room for one overdue input, so the rest of the player's builds are rejected as by a full queue and the blocks they placed never appear. While `61a73bab` (`predict-build` sub-step 1) added `ServerStats::builds_stalled` and per-seat `BuildOutcome::Dropped` / `BuildOutcome::Refused` wire spans, a build on a refused input is still counted server-side only as `inputs_refused`, so builds lost this way hide among other refusals.

### Notes
An overdue input that carries a build keeps its place in the player's queue (`server/src/pilot.rs#receive`), but `input_room` (`server/src/sim.rs`) sizes the queue for one overdue input. A burst of overdue builds from a client that fell behind fills it and the rest are refused as for a full queue. Size the room for it, or say why refusing them is right. Merged from B-H7GOXVVDLYU2I7N4.
- `61a73bab` added `ServerStats::builds_stalled` (`server/src/stats.rs#ServerStats`, `server/src/sim.rs`) and per-seat `BuildOutcome::Dropped` / `BuildOutcome::Refused` wire spans (`server/src/pilot.rs`), leaving `input_room` sizing and a server-side `builds_refused` counter (`server/src/sim.rs#Sim::take_inputs` still increments only `inputs_refused` on `Received::Refused`). Count builds lost to a refused input apart on the server, beside the builds' Denied and Stalled counts.


## Next
Reproduce the loss in a test, then size the room and count the refused builds.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
