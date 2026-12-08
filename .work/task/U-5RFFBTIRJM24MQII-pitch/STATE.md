---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - pitch is in MoveInput and ActorState, carried on the wire to other clients, with the protocol and MORK_API_VERSION bumped as the change needs
  - the pitch layer bends the doll's upper body to the player's pitch, within limits read from content
  - a test feeds two replicas the same snapshot stream with a changing pitch and they derive identical poses per tick
  - a CI shot from a second client shows another player's doll bending to a scripted player's pitch (up, level, down)
  - CI (linux, windows) is green on the merged result
---

# task/pitch

## Purpose
Avatar task 4 (slice/avatar PLAN.md): pitch in MoveInput and ActorState, carried to other clients, and the pitch layer that bends the doll to it.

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
