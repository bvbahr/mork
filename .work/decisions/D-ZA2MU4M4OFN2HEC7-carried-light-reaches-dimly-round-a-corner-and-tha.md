---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - light shows where no straight ray from its lamp reaches
  - you change how carried light spreads or is blended
refs:
  - core/src/world/light.rs#carried_corner
---

# D-ZA2MU4M4OFN2HEC7 Carried light reaches dimly round a corner, and that is how the game looks

## Context
Carried light spreads from voxel to voxel, so it gets round an edge no ray would: about 1.5 m down a wall for a glowstick on the roof. The owner turned down a corner grid of it on 2026-12-16 because its brighter, wider fold looked like paper folded over the edge.

## Decision
The dim fold the game has is accepted (the owner, 2026-12-22, sheet light-round-corners). A faster way of drawing carried light must give the same levels, and no brighter or wider fold.

## Why
It reads as light bounced off the surroundings and costs nothing. Following each lamp's rays is what the flashlight does, and that once put the terrain over its share.

## Consequences
The corner grid that took the brightest of eight voxels at each corner is dead, since it lights the rim a level too high. The form that packs the levels as they are stays open.
