---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you change movement, step_height or a kind's habitus
  - you add terrain or blocks a walker must cross
refs:
  - core/src/movement.rs#step
  - core/src/content/habitus.rs#MorkHabitus
  - content/packs/mork.body.ts
---

# D-4DJW22T654YXHX4K One block of rise is walked, not jumped; two blocks are a wall

## Context
The owner (2026-12-09): a single block of elevation change is walkable, so a normal avatar or mob does not jump up it. A voxel is 0.5 m (coords.rs, VOXELS_PER_METRE 2). Movement already steps a grounded actor up to its habitus' step_height, and every base kind, the player's body and the bestiary, has 0.6 m; movement's tests prove a one-voxel ledge is stepped onto and a two-voxel one is a wall.

## Decision
- A rise of one voxel is walked, not jumped: a normal walking kind's step_height is at least one voxel and below two, so one block is a step and two are a wall.
- On faceted ground such a kind's step counts blocks and not height, since a block placed on a slope stands higher or lower than one voxel (D-MFMGBNQYWUHHQKIB, 2026-12-28). The rule stays: one is walked, two are a wall.
- A kind below that is the exception content names on purpose (a small critter), not a default.
- Real stairs are specialised blocks, not a taller step: a 0.5 m stair block holds two steps of its own (B-M2JZ2DIJE4SPQOWB), so step_height never grows to make a staircase of whole blocks walkable.

## Why
Terrain of whole blocks would otherwise ask a jump at every rise, which no player expects of a walk; one block a step keeps the 0.5 m grid walkable while two blocks stay a wall that building and terrain can rely on.

## Consequences
- Content's step_height for a walking kind is judged against one voxel when a kind is added.
- The step lifts the actor at once; the eye and the body follow it over a few frames (D-BWD3ZZNLOFHRNKOO).
