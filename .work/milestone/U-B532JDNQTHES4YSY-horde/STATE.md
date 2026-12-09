---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - Hundreds of actors in view stay within the frame budget on the reference machine, with instanced GPU skinning and composer LOD
  - Actors path through 3D voxel space, including stairs, ladders and climbing
  - Activity tiers and catch-up keep unwatched regions alive within a stated tolerance
  - Per-entity snapshot priorities keep bandwidth per client within a measured budget, and whether prediction widens to held items and actors is decided from measurements
---

# milestone/horde

## Purpose
Reach the scale the game needs: hundreds of actors, some of them zombies, smooth on the reference machine in multiplayer.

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
- 2026-12-04 initialized
- 2026-12-04 owner (BR) ruled on review-1 finding 7: own-movement and block prediction and the content handshake move into shared-world; horde keeps only widening prediction; moddable keeps third-party packs
