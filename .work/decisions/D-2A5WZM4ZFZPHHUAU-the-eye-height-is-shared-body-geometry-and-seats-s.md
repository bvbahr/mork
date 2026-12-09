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
---

# D-2A5WZM4ZFZPHHUAU The eye height is shared body geometry, and seats spawn in spaced columns

## Context
The client's camera reads the eye height, but it sits in the habitus that server and client must share.

## Decision
The eye height is part of each actor kind's peer-shared habitus, and seats spawn in columns spaced by a content value along x (0 lets scenarios stack them).

## Why
The eye height is body geometry: the server measures dig and place reach from the eyes, and prediction needs one habitus on both sides. Spacing by seat is deterministic and needs no search of the world.

## Consequences
- Changing the eye height changes the full digest, so server and client must agree on it.
- A spawn column is a function of the seat, not of what stands there, so a column whose surface was built over is not avoided.
- The eye height is no longer free tuning for a kind drawn as a doll: it must lie within 1 cm of the doll's standing eye, or the kind fails at load (2026-12-08, slice/avatar).
