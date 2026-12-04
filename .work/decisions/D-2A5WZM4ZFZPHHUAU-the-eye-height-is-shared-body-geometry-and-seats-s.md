---
status: accepted
date: 2026-12-05
read_if:
  - you change movement content, the camera's eye or spawning
refs:
  - core/src/content.rs#MovementContent
  - server/src/actors.rs#spawn_state
---

# D-2A5WZM4ZFZPHHUAU The eye height is shared body geometry, and seats spawn in spaced columns

## Context
Only the client's camera reads the eye height today, but it sits in the movement content that server and client must share.

## Decision
The eye height stays in the peer-shared movement content, and seats spawn in columns spaced by a content value along x (0 lets scenarios stack them).

## Why
The eye height is body geometry: slice 6c's dig reach measures from the eyes on the server, and slice 8's prediction needs one body on both sides. Spacing by seat is deterministic and needs no search of the world.

## Consequences
- Changing the eye height changes the content identity, so server and client must agree on it.
- A spawn column is a function of the seat, not of the terrain, so it can land in solid ground until spawns come from the terrain.
