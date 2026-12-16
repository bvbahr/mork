---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you change how a mob sees, or the light it judges by
  - you change the light flood, carried lights, the beam or its walk
refs:
  - core/src/world/perception.rs#perceive
  - core/src/world/perception.rs#BodyLight
  - core/src/world/cone.rs#line_of_sight_clear
  - core/src/world/cone.rs#light_at
---

# D-CK4TW5OW3IWJX3LO Perception is a pure core function over the client's own light code

## Context
The first mob had to see players by light (slice zombie, milestone criterion 6). The server had no light of its own, and D-DN5S2O3ILYK6OQWP holds one sim light model with the picture never darker than the sim.

## Decision
Perception lives in the core beside the light it reads and is a pure function of its inputs; the server only gathers them. A target's light is computed by the client's own light code, carried and cone lights included, and line of sight uses the beam's own traversal.

## Why
A server light model of its own would be cheaper but would disagree with the picture under overhangs and in caves, so a player would be hunted while their screen shows them hidden. If the flood costs too much the remedy is computing it less often, not computing something else. Sharing the beam's traversal gives perception the same tie rule as the light it judges, with no second walker to drift from it. The glowstick scenarios do not establish how hunting by a cone light feels in play.

## Consequences
A shared walker with the opacity box's coarse skip for both consumers is worth building only if perception's line of sight shows in a measured tick.
