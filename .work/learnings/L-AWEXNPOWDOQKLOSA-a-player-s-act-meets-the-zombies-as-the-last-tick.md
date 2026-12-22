---
date: 2026-12-22
read_if:
  - you compare where a client shows an actor with where the server has it
  - you change the order in which the sim steps players and mobs
refs:
  - server/tests/world/widen.rs
---

# L-AWEXNPOWDOQKLOSA A player's act meets the zombies as the last tick before its own left them

## Observation
The sim steps players before zombies in a tick. So an act that arrives in time for a tick meets the zombies as the tick before left them, and not as the newest state a client has heard, nor as its own tick leaves them.

## Why it matters
A comparison of where a client showed a body with where the server had it is off by a tick unless it takes that one. At a chase that is about as much as the errors it is to judge.
