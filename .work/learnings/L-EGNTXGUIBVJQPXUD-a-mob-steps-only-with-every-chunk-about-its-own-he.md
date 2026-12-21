---
date: 2026-12-21
read_if:
  - content or a test places mobs near a player and expects them to move
  - a mob near a player stands still
refs:
  - server/src/residency.rs#holds_around
---

# L-EGNTXGUIBVJQPXUD A mob steps only with every chunk about its own held, so one within the sim's reach in metres but two chunks from the player stands still

## Observation
The ground a player holds is held a chunk at a time, and an actor is stepped only where the whole ring of chunks about its own is held. A zombie of the first demo horde stood within the 16 m reach, two chunks off, and never moved. The base spawn made it worse: its ground falls 16 m within 14 m, so mobs placed about it landed in chunks nobody held.

## Why it matters
Distance alone does not say whether a placed mob is live, and a horde that stands still ticks cheaply, so a measurement of it proves nothing about a live one.
