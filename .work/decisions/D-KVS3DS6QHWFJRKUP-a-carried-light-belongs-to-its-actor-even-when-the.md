---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - you change carried light, actor shading or light slot publication
refs:
  - core/src/world/light.rs#actor_light
  - core/src/replica/lights.rs#LightSlot
  - core/src/replica/beams.rs
  - client/src/carried.h
  - core/src/replica/check.rs#LightCheck
---

# D-KVS3DS6QHWFJRKUP A carried light belongs to its actor even when the actor is not drawn

## Context
A carrier outside the view or beyond the client's figure limit can still light visible ground. Dropping its light with its figure could make the picture darker than the sim (D-DN5S2O3ILYK6OQWP).

## Decision
Budget light slots for the actors the server reports, independently of drawing. Judge each published light against the state it was built from.

## Why
A moving point source should not force terrain remeshes at every step. A separate block-light flood keeps the same walls dark as the sim, unlike a radial glow through walls. A figure needs the light over its body, not just the time of day, or a cave would light it as outdoors. Full-value hues and channel-wise maxima preserve the strongest source without adding overlapping lights into a brighter pool.

## Consequences
Waiting for a whole result can lag a moving carrier, but mixing a new origin or colour with old samples could show light through a wall or from a previous occupant. Comparing against the newest replica is meaningful only once changes have settled (D-XDQ52J3CWCCNGQVL).
