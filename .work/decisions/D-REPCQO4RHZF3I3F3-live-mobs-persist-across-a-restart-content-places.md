---
status: accepted
date: 2026-12-13
read_if:
  - you change where or when mobs are spawned
  - you save or restore actors
refs:
  - server/src/block.rs#from_world
  - server/src/sim.rs#spawn_content_mobs
---

# D-REPCQO4RHZF3I3F3 Live mobs persist across a restart; content places mobs only in a new world

## Context
Before slice persist, content placed mobs at every start. The owner chose their continuity (owner, sheet 2026-12-13-persist: mob-continuity=persist).

## Decision
Content places mobs only when a world is created. A restart restores the live mobs, their kinds and movement states, desk additions and removals included, and an empty saved set restores none.

## Why
A world that survives a restart should not reroll what lives in it: placing content mobs again on each start would bring back the ones players killed and duplicate the rest. Restoring the saved set makes a restart invisible to play.

## Consequences
Changing content's mob placement affects new worlds only; mob room is part of the save's declared capacities.
