---
status: accepted
date: 2026-12-05
read_if:
  - you change an actor kind's habitus, the camera's eye or spawning
refs:
  - core/src/content/habitus.rs#MorkHabitus
  - core/src/content/server.rs#ServerPlayersContent
  - server/src/actors.rs#spawn_state
  - core/src/actors/doll.rs#validate_eye_height
  - core/src/movement.rs#stand
  - core/src/world/store.rs#ChunkStore::topmost_below_seeded
  - core/src/world/store.rs#ChunkStore::seed_top
---

# D-2A5WZM4ZFZPHHUAU The eye height is shared body geometry, and seats spawn in spaced columns

## Context
The client's camera reads the eye height, but it sits in the habitus that server and client must share.

## Decision
The eye height is part of each actor kind's peer-shared habitus, and seats spawn in columns spaced by a content value along x (0 lets scenarios stack them).

## Why
The eye height is body geometry: the server measures dig and place reach from the eyes, and prediction needs one habitus on both sides. Spacing by seat is deterministic and needs no search for a column.

## Consequences
- Changing the eye height changes the full digest, so server and client must agree on it.
- A spawn column is a function of the seat, not of what stands there. Since task/spawn-standing (2026-12-10) a new player stands on the highest solid ground over the columns its box covers, buildings and edits included, with headroom for its box, found at the join: it never lands in solid ground nor falls to its first footing, except where no covered column has room for its box, as under a pillar to the world's top, where it stands on the world's floor whatever is there, pending the owner's pillar-fallback. Which surface to stand on, and what a column walled to the world's top does, are open owner calls (drive-calls/2026-12-10-spawn-fetch).
- The eye height is no longer free tuning for a kind drawn as a doll: it must lie within 1 cm of the doll's standing eye, or the kind fails at load (2026-12-08, slice/avatar).
