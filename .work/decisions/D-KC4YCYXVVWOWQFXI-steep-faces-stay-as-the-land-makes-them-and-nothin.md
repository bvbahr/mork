---
status: accepted
date: 2026-12-24
read_if:
  - you find a spot on natural ground that zombies cannot walk up to
  - you want the generator to add or remove steep faces for the sake of play
refs:
  - core/src/world/worldgen.rs#MorkWorldgen
---

# D-KC4YCYXVVWOWQFXI Steep faces stay as the land makes them, and nothing is built to make or prevent a safe spot

## Context
Natural ground is walked up to a steepness (D-BBQJOQ6UQIO44Q34). Above it, land can hold spots that zombies do not walk up to. The sheet map-design asked whether such faces stay.

## Decision
The owner, 2026-12-23 (sheet map-design, refuge = yes): "that is, no special code needed for this." Our reading: steep faces stay as the land makes them, and nothing is built to make a safe spot or to prevent one.

## Why
The owner wants no special code for it. The steep country that is there to be found keeps its shapes.

## Consequences
- A steep face stops a straight walk and is no promise of safety: zombies can bash by the time this ground comes in.
- A spot that turns out too safe is a matter for how zombies act, or for content's numbers, and not for a rule in the generator.
