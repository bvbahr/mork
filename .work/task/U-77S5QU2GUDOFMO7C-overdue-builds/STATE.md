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
awaiting: owner
awaiting_since: 2026-12-22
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
Hold: the owner's answer to late-builds, drive-calls/2026-12-22-late-builds of the shelf: may the simple fix merge with the ladder case open (criterion 1)

On merge-simple: reword criterion 1 for the open case, merge main in, CI, counted merge, harvest, close. On close-it-all: a planner's design for what the queue keeps, first.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Branch task/overdue-builds at eeed1c34 (the tree of a142f343): the room is MAX_PREDICTED_BUILDS + lead + 2, 3,584 bytes more a player. every_build_a_client_can_have_pending_survives_a_link_that_held_them_all failed before the change; builds_past_the_room_are_refused fills the real room; stalled_and_refused_builds_reach_the_outbox_as_spans_before_actors holds the count apart. mise run check and the suite pass (1990 passed, 22 skipped, 120 s of 151).
- Review (briefs/overdue-builds-review-result.md on the shelf): one medium, more than lead + 2 ladder actions beside 64 builds lose a build. A fix with shares of its own for builds and the rest (044f04c9) closed it and brought two mediums of its own (overdue-builds-verify-result.md), so it was reverted: criterion 1 is not met in that one case.

## Harvest
- [ ] decision: amend D-WOOMKLKSYA4SIZUH: the queue holds the lead window plus two, and MAX_PREDICTED_BUILDS more for overdue inputs that keep their places; a held link makes every build in it overdue at once; ladder actions share the room; what is lost is counted (builds_refused); N late builds delay the inputs behind them by up to N ticks
- [ ] learning: a fold or a share judged by when a waiting input will apply is wrong once a stall or a drain changes that; both faults of 044f04c9 came from it
- [ ] backlog: the client sends builds its table cannot track, so what it can owe has no declared limit
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
