---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - you change what blocks or pieces can be broken
  - you add an AI behaviour or make enemies smarter
refs:
  - core/src/build.rs
  - server/src/sim/bashing.rs
---

# D-T5XZ24HUDQ6WR2KP In deadvox, everything is breakable by every actor, and enemies are dumb

## Context
Skelly's enemies were dumb and everything could be broken. deadvox keeps that while adding players who share a world.

## Decision
- In deadvox, all actors can break terrain and buildings. Its enemies wander until they notice a player, and then the horde's zombie walks straight at them (D-4CAVBY52XNUR55NB, which replaced the shared flow field for it). These are deadvox's rules, not requirements on another game.
- A smarter stalker (GOAP or similar) is far-future work.

## Why
- Everything breakable means no base is permanently safe. That serves dread, and sieges emerge from bash costs.
- Dumb enemies are cheaper and scarier in numbers.

## Consequences
- Bash costs, not walls, decide how a siege goes; they are tuned in content.
