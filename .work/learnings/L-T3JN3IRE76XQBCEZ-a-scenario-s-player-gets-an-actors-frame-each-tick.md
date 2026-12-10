---
date: 2026-12-10
read_if:
  - you write a server scenario that needs actor or tick state but no world
refs:
  - server/tests/night.rs
---

# L-T3JN3IRE76XQBCEZ A scenario's player gets an actors frame each tick without a world

## Observation
A scenario's player receives an actors frame every tick once seated, whether or not it has opened a world: the server sends one per tick to a seated player. From task/day (U-5RFBKF3TATFB4GUA).

## Why it matters
A scenario that only needs ticks' worth of actor state (the sky, the clock) can skip loading a world, which keeps it short and its failures about what it tests.
