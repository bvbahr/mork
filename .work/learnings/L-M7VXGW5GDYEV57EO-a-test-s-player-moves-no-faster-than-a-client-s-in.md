---
date: 2026-12-26
read_if:
  - you write a course in which a test moves the player
  - you grade what a pursuit does from a set time on
refs:
  - server/src/sim/pack.rs
---

# L-M7VXGW5GDYEV57EO A test's player moves no faster than a client's inputs let it, and an arrival is seen

## Observation
A course set its player's place on every tick, from 5 m/s one way to 5 m/s back in one, which no player can. It graded a pursuit nobody can cause, and arrival, read from the clock, hid hunters that had not come.

## Why it matters
A test's player starts, turns and stops no faster than the inputs of a client would let them, and an arrival is seen, not timed.
