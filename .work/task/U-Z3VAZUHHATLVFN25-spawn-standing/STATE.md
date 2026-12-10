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
A new player spawns standing on its spawn column's ground, buildings and edits included, instead of
dropping from a fixed height above the terrain seed's surface, which reads as a fault on every join.

## Scope
In: where a new player is placed (server/src/actors.rs#spawn_state, core/src/movement.rs#stand), the
column search it rests on (core/src/world/store.rs#ChunkStore::topmost_below), `spawn_height_m` out of
content and code, the tests and scripts that waited for a player to land.
Out: where a returning character is restored (where it was left); avoiding a built-over spawn column
(D-2A5WZM4ZFZPHHUAU: the column is a function of the seat).

## Context & constraints
The store is the world's truth: an edited chunk is held whole, and every other chunk is the terrain
seed's, which the voxel path (`block_at`) defines bit for bit. What the sim's residency will hold of
the spawn column is therefore known at the join without any chunk resident, so the player is placed
on the tick it joins and waits, standing, for its chunks before it steps (D-4CXQJOFPTWSCCYRH), as
before. Static allocation and per-build determinism hold: the search allocates nothing and reads only
the store and the seed.

### Origin
Promoted from backlog: B-BERSMNCMPEO32DWV A player spawns standing on its column's ground, not dropped from above it

### Why
The owner (2026-12-09, judging play-in-eyes): a player spawns a few metres up and drops to the ground. spawn_state places it spawn_height_m (6 m in content) above the terrain seed's surface on purpose, since that surface knows neither buildings nor edits; but a player who drops on every join reads as a fault.

### Notes
- Stand the player on the column's highest solid voxel once its chunks are resident (buildings and edits included), and spawn_height_m goes.


## Next
Run the full suite and the walkers, action and pitch scripts in software; push for CI is the lead's (no push from the coder); report the join's wait and the search's cost.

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
- 2026-12-10 a new player stands on its spawn column's highest solid voxel over the box it covers, found in the store and the seed at the join (ChunkStore::topmost_below, movement::stand); spawn_height_m gone
