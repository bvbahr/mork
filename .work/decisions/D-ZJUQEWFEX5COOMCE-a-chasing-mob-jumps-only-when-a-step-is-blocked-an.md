---
status: accepted
date: 2026-12-15
read_if:
  - you change mob movement over ledges, jumping or a kind's habitus
refs:
  - core/src/movement.rs#jump_clears_step
  - server/src/sim.rs#step_mob
---

# D-ZJUQEWFEX5COOMCE A chasing mob jumps only when a step is blocked and its jump clears the ledge; idle mobs never jump

## Context
Enemies are dumb and chase by steering and collision alone (D-T5XZ24HUDQ6WR2KP); pathing is the horde's. A chasing mob still meets ledges.

## Decision
A grounded chasing mob jumps only when a horizontal step is blocked past its step height and its habitus's bounded jump apex clears the ledge with headroom, probed within the held neighbourhood. Idle mobs never jump.

## Why
It keeps one-voxel auto-stepping (D-4DJW22T654YXHX4K) and climbs only where the habitus can, without a planner. Bounding the apex probe keeps it inside what the sim holds. Never jumping while idle keeps calm shambling visibly distinct from chasing.

## Consequences
Whether a kind climbs is its habitus's: the shipped zombie's jump clears no two-voxel wall, so it never jumps on whole-voxel terrain. Reaching a player around walls and up stairs beyond that is the horde's pathing, not a smarter jump.
