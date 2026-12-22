---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you change what perception does when a chunk or a column's tops are not held
  - you change residency's loads or what it holds per column
refs:
  - server/src/residency.rs#column_tops
  - server/src/stats.rs#perception_unavailable
  - core/src/world/perception.rs#perceive
---

# D-V7BDVW6K5X63QNOG Perception reads only what the sim holds, and residency holds its columns' seed tops

## Context
Perception needs the chunks of a target's light box and its columns' tops. Asking the generator for a column top on the tick, for every column of a 37 by 37 box, cost repeated generation each tick.

## Decision
A target whose box chunk or column tops are not held at a look is unseen until the next look and counted, never guessed as open sky or solid ground, and a top is never generated on the tick; a line of sight entering an unheld chunk is blocked. Chunks beyond the world's vertical span are laid from the tops, as the client lays them. Residency holds the seed tops of its columns, built on the generation pool as part of the column's load and published under its deterministic contract.

## Why
The client draws what it has, but the server decides a hunt, and a guess would make a sighting depend on load timing or disagree with the picture. Unseen is the one answer that is never a false sighting, and the count shows when the policy bites. Holding the tops as a load keeps what perception can read a function of the sim's inputs, not of thread speed, and adds no generation to the tick.

## Consequences
Residency's memory grows by the tops of each held column, counted in its footprint. A change of ground or light reaches perception at the player's next look, since read time applies the sky store's heights to the seed tops as the client does.
