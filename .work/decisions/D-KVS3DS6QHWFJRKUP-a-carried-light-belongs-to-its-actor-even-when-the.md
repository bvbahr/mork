---
status: accepted
importance: structural
date: 2026-12-12
read_if:
  - you change carried light, actor shading or light slot publication
refs:
  - core/src/world/light.rs#actor_light
  - core/src/replica/lights.rs#LightSlot
  - core/src/replica/lights.rs#Rank
  - core/src/replica/lights.rs#light_told
  - core/src/replica/beams.rs
  - client/src/carried.h
  - core/src/replica/check.rs#LightCheck
---

# D-KVS3DS6QHWFJRKUP A carried light belongs to its actor even when the actor is not drawn

## Context
A carrier outside the view or beyond the client's figure limit can still light visible ground. Dropping its light with its figure could make the picture darker than the sim (D-DN5S2O3ILYK6OQWP). The told set can be larger than the slots (D-PLHL4VJV6T22U665), so slots cannot be had for every actor the server reports.

## Decision
Light slots are bounded, so they go to the eligible actors of the told set nearest the player's eye, independently of drawing:
- The player's own actor comes first, then the others by distance from the eye, then by actor id, so that no two tie and who holds a slot depends on the set and not on the order its words came in.
- An eligible actor outside the bound takes the slotless fallback (full sky light, no block light), so a nearer non-carrier can hold a slot ahead of a farther carrier.
- An ineligible actor (a kind the client has no habitus for, or a body outside the world) is unlit and holds no slot, which is not the same as an eligible one beyond the bound.

Judge each published light against the state it was built from.

## Why
A moving point source should not force terrain remeshes at every step. A separate block-light flood keeps the same walls dark as the sim, unlike a radial glow through walls. A figure needs the light over its body, not just the time of day, or a cave would light it as outdoors. Full-value hues and channel-wise maxima preserve the strongest source without adding overlapping lights into a brighter pool.

## Consequences
Waiting for a whole result can lag a moving carrier, but mixing a new origin or colour with old samples could show light through a wall or from a previous occupant. Comparing against the newest replica is meaningful only once changes have settled (D-XDQ52J3CWCCNGQVL).
