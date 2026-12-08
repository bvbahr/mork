---
status: accepted
date: 2026-12-04
read_if:
  - you change what blocks or pieces can be broken
  - you add an AI behaviour or make enemies smarter
refs:
  - core/src/build.rs
---

# D-T5XZ24HUDQ6WR2KP Everything is breakable by every actor, and enemies are dumb

## Context
Skelly's enemies were dumb and everything could be broken. mork keeps that while adding players who share a world.

## Decision
- Terrain and buildings are breakable by every actor, enemies and players alike.
- Enemies are very dumb: they wander, and use the shared flow field once they have noticed a player.
- A smarter stalker (GOAP or similar) is far-future work.

## Why
- Everything breakable means no base is permanently safe. That serves dread, and sieges emerge from bash costs.
- Dumb enemies are cheaper and scarier in numbers.

## Consequences
- Bash costs, not walls, decide how a siege goes; they are tuned in content.
