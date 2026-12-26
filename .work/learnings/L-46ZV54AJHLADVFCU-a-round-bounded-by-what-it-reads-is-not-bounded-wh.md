---
date: 2026-12-26
read_if:
  - you bound a pass over candidates by its reads or its cost
refs:
  - server/src/sim/herds/unfold.rs#MAX_TRIES_PER_TICK
---

# L-46ZV54AJHLADVFCU A round bounded by what it reads is not bounded while a try can fail before its first read

## Observation
The pass that brings zombies out was to end a tick's round after a number of reads of the ground. Most spots are refused before anything is read, for a player or another body too near, so a round of such spots would have gone on without end within its bound.

## Why it matters
A bound holds only on what every turn of the loop spends. Where a try can fail for free, the tries need a bound of their own beside the dear thing's.
