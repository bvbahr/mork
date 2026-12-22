---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you change the default world's terrain numbers or its generator
  - you add trees, rocks or regions to the world
refs:
  - core/src/content/worldgen.rs#WorldgenContent
---

# D-EMEOATUI2UBTABFN The default world is gentle where one lives, with steep regions to find

## Context
The default world's shape was never designed or agreed. Slopes smooth a rise of one block and leave anything steeper a wall, so the look is weak wherever the ground is steep.

## Decision
The owner, 2026-12-23 (sheet look-study, relief = mixed): most ground is gentle, with steep regions kept as places to find. Caves stay.

## Why
The look then works where most play happens, while cliffs and lookouts stay in the world. Calm ground everywhere would have cost the climbing, and today's ground the look.

## Consequences
- The steep regions look rougher, and nothing drawn so far shows the mix, so it needs a design and frames the owner judges.
- A changed generator starts every world anew. Trees and rocks do so too, so both come in one change.
- Hunts, spawns and measurements on rough ground stay needed: steep ground remains in the world.
