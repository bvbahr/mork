---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-14
success_criteria:
  - 'a test read of the actors frame never sees a frame cut by the pump cap: it pumps the split frame to its end before reading, or the core says the frame is incomplete'
  - a capi module test splits Event::Actors from its trailing Event::Actor at the pump cap and is seen to fail before the fix
  - Crowd::hunt reads the hunter through that path; the suite and dev-proc check pass
---

# task/hunt-split-frame

## Purpose
The crowd hunt aborts runs (a measured suite on 4ce42c15, and it runs in scenario-world on the reference machine): ScriptedClient::told_actor reads CoreApi::told_actors after one capped pump, which can end between an Actors header and its trailing Actor events, so the hunter (the frame's last actor) reads as absent (overarching review 53, finding 1).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-ESKC5RMST2NMGDNH The crowd's hunt can lose the hunter from the watcher's frame `mork-server::world crowd` aborted on the measuring host (suite-measure of 4ce42c15, 2026-12-14) with `hunter still in frame` at `server/tests/support/world.rs` (`Crowd::hunt`, the `told_actor(hunter.id)` after the timed ticks): the hunter left player 0's actors frame during the hunt window. The branch measured changed nothing under `server/` but a comment, so it is a flake of the test as it stands; CI and earlier measured runs passed. Why it matters: a measured run that fails on it is retaken, which costs a slot on the measuring host.

Likely fixes to weigh: keep the hunter within the watcher's frame for the window (place the prey nearer, or bound the hunt's range), or judge the hunt from the server's own record instead of the watcher's frame.

### Why
TODO: the need or problem, and who has it.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
TODO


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
- 2026-12-14 initialized
- 2026-12-14 phase initialize → execute
