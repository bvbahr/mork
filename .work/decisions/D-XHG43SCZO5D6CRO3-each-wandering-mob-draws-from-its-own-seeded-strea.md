---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you change idle wander or a mob's randomness
  - you change what happens when a chase ends
refs:
  - server/src/mobs.rs#WanderStream
  - server/src/mobs.rs#WanderState
  - content/packs/mork.bestiary.ts
---

# D-XHG43SCZO5D6CRO3 Each wandering mob draws from its own seeded stream, pauses slack between legs and re-anchors home after a chase

## Context
The owner's speed-tells rule (2026-12-13): slow travel and slack pauses tell idle wandering from the 3.0 m/s chase while moving, since the walk clip hides the chase stance above 0.3 m/s.

## Decision
Each mob's wander stream is seeded from the world's secret and terrain seeds and its actor handle. It pauses in its slack stance between legs, abandons a blocked leg, and when a chase ends re-anchors home where it stands, in a fresh pause.

## Why
A stream per mob keeps one mob's wander from shifting when another chases or stalls, so behaviour stays deterministic per build and reproducible in tests. Seeding from the secret seed keeps unseen wander unpredictable to clients (D-FM5HROUS7T3JWQNK). Re-anchoring avoids a cross-map trek back to spawn after a long chase, and the pause makes giving up readable.

## Consequences
Wander content is refused where its pause cannot bring a mob to rest, so every leg starts from rest and a stall is never misread. A shared stream across mobs would couple them and is ruled out.
