---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you build perception, stealth or anything that asks whether a voxel is seen
  - you change the picture's light curve or let players change it
refs:
  - core/src/world/light.rs#perceived
  - client/src/sky.h#SKY_GLSL
  - core/src/content/view.rs#LightCurveContent
  - core/src/content/actors.rs#ActorsContent
  - core/src/content/actors/kinds.rs#SightRanges
  - core/src/world/perception.rs#perceive
---

# D-IKUFEJPLYD5D3JUI Perception counts a voxel as seen from a threshold light level in shared content

## Context
Amends D-DN5S2O3ILYK6OQWP. The picture's curve draws a level at its share of the brightest raised to an exponent (2.2 shipped), so level 1 draws at about 0.07 of full brightness encoded, near black. The never-darker rule is tested on levels and passes under any curve, so its purpose, never to look hidden while the game counts you lit, is not met at the lowest levels. The curve is in each client's local view settings and the server never has it (the owner's night-tune answer on dim-end, 2026-12-10).

## Decision
- Perception counts a voxel as seen from a threshold light level in shared content (`seen_from_level`), chosen against the shipped curve.
- The curve's exponent stays local; whether a player may change it is B-JY4HKYVLDYMUESVT's call.

## Why
- Only a level in shared content is something the server and every client agree on.
- Choosing it against the shipped curve keeps "seen" where a player can see.

## Consequences
- The threshold is in the shared actors content (slice/zombie), and core perception's tests hold that a voxel lit below it is not seen.
- The picture's never-darker test is unchanged in meaning.
