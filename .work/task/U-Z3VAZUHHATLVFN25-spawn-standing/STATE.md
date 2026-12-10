---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'a joining player stands on its column''s highest solid voxel, buildings and edits included, on the tick it is placed: a test with a building and an edit over the spawn column shows it standing on them and never falling'
  - spawn_height_m is gone from content and code; seats still spawn in spaced columns (D-2A5WZM4ZFZPHHUAU)
  - 'a join waits for the spawn column''s chunks only as long as they take to load, with no added tick work: the join and tick-budget tests hold, and the time a join waits is reported'
  - the scripted walkers' and builders' shots still show their players standing where the server put them; CI green on the branch
---

# task/spawn-standing

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-BERSMNCMPEO32DWV A player spawns standing on its column's ground, not dropped from above it

### Why
The owner (2026-12-09, judging play-in-eyes): a player spawns a few metres up and drops to the ground. spawn_state places it spawn_height_m (6 m in content) above the terrain seed's surface on purpose, since that surface knows neither buildings nor edits; but a player who drops on every join reads as a fault.

### Notes
- Stand the player on the column's highest solid voxel once its chunks are resident (buildings and edits included), and spawn_height_m goes.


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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
