---
status: accepted
date: 2026-12-22
read_if:
  - reading a body's kept light, changing the level mobs see from, or giving a kind its own
refs:
  - core/src/world/perception.rs#sight_reach
  - core/src/world/light.rs#ActorBox
---

# D-FHSEIUEE5L6YNQYX The light mobs see by is flooded only as far as it can reach their threshold

## Context
The light on every seen player was flooded through its whole box each time they moved, which led the server's slowest ticks. Most of that box lies too far away for its light to matter.

## Decision
The flood stops as many voxels from the body as light can lose on its way and still be at the level mobs see from. Where any phase of the day lifts every trace of sky light to that level, it keeps the whole box. The reach is chosen once, for all phases, when the server is built.

## Why
Light loses a level at every voxel, so what mobs see stays exactly the same. A shorter flood that followed the sky of the moment would be cheaper still at times, but a body's light is kept while the sky changes above it.

## Consequences
- A kept level under the threshold may be lower than the voxel's light. Nothing reads such a level today, and nothing may start to without taking the whole box.
- If kinds get thresholds of their own, the lowest of them sets the reach.
- Whether light is known at all is still judged over the whole box, so the short flood never answers earlier than the long one did.
