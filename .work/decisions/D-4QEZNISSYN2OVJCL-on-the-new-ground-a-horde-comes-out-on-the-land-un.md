---
status: accepted
importance: structural
date: 2026-12-27
read_if:
  - you change where or when zombies come out of a horde
  - you change what a building does to the ground under it
refs:
  - server/src/sim/herds/unfold.rs#step_herds
---

# D-4QEZNISSYN2OVJCL On the new ground a horde comes out on the land under any roof, never on the topmost voxel

## Context
On the new ground the pass that brings zombies out of a horde began at the topmost solid voxel. Over a house that is its roof, and over a road tunnel the search could stop inside the bore.

## Decision
A horde's zombie is put down on the land, whatever stands over it: on the floor of the ground storey inside a house's walls, on the land or the landing under its eaves, on the hill above a tunnel's crown. The land's height is asked of the map, not found by going down through voxels.

## Why
- A horde walks on the land. One that turns up on a roof has come from nowhere, and can only fall or stand there.
- The search down from the top costs the more the higher a house is, and would have to tell a roof from a floor by looking at blocks, which the plans of the houses don't promise.
- What the pass knows of a house stays in one function of the chunk store (`land_top`), so that reworked houses change one place.

## Consequences
- A horde can come out inside a house. How that looks is bounded by D-TIRTXQGYAHLUCKXA: never within a player's reach.
- A place edited by players is judged by what stands there now, after the land's height is known.
