---
date: 2026-12-23
read_if:
  - you compare walkers' terrain or actor time between two builds on the reference machine
refs:
---

# L-GVK2U737DCZRMJY4 Walkers' actor and terrain p99 move against each other between two modes on any build, so read the two together

## Observation
In walkers on the reference machine, a run lands in one of two modes: terrain's p99 high and the actors' low, or the other way round. Both modes turn up on the same build, so one part's p99 can move with no change to its code.

## Why it matters
One part read alone shows a gain or a loss that is only the mode. Compare runs taken in turn, several pairs of them, and read the terrain, the actors and the whole GPU time together. Task/corner-grid's five pairs held its gain in terrain in 5 of 5, with the whole GPU p99 lower too.
