---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you change how hordes travel or how a mob of a horde wanders
  - you add something that draws hordes
refs:
  - server/src/sim/herds/travel.rs#step_travel
  - server/src/mobs.rs#HerdAnchor
---

# D-PR3F3LIQMHX42BNI A horde's place travels on without its live zombies, and they keep to it

## Context
A player who stands still while a horde is about could keep its live zombies near for ever, or be passed by them. The owner chose that a horde walks on (sheet 2026-12-25, `passing` = `walks-on`) and travels between places (`goals` = `places`), with players on the server or without.

## Decision
A horde's place travels on whether its zombies are folded or out, and nothing stops it. A live zombie that has fallen behind wanders toward that place, leg by leg. A hunt comes before it, and afterwards the zombie goes back to its horde.

## Why
- The place is a line in a table that nobody sees, so walls and cliffs need no way round them; what comes out is put on real ground.
- With one place for both, zombies left behind and zombies still folded meet again, and a stay in one spot does not gather every horde that ever came by.
- Goals are drawn about a home, or hordes would drift apart over days and the land would empty.

## Consequences
- The horde's pace has to stay under what a wandering zombie covers with its pauses, or the live ones never catch up. The margin is small.
- A folded zombie is held by no pit and no pen.
- What is to draw a horde later, a noise or a light, only has to set its goal.
