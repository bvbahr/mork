---
status: accepted
importance: structural
date: 2026-12-24
read_if:
  - you design a mine, a cellar, a bunker or anything else under the ground
  - you change where caves may run
refs:
  - core/src/world/worldgen.rs#generate_chunk
---

# D-NXGNJH7OMXZ5YCKO What lies under the ground belongs to the place above it or to the road tunnel it opens from

## Context
Mines, cellars and bunkers come later, and nobody has designed one. The owner, 2026-12-23 (sheet map-design, rough): "and especially thinking about subterranean POIs". What is laid out now must not have to move for them.

## Decision
What lies under the ground belongs to the place above it, or to the road tunnel it opens from.
- Each place has a reserve that never leaves its own square, at any depth. Caves and tunnels keep off it.
- A tunnel has a strip to each side that caves keep off.

Only whose the ground is, and what keeps off it, is settled.

## Why
Owned by something that is already laid out, a mine needs no search of its own, and no road, place or building moves when one is added. Whatever is not needed for that waits until somebody designs the first one.

## Consequences
- The strip is kept free and is no promise that all of it can be dug out: another road's bank may shape the land above it.
- A mine that should reach another place's needs a rule of its own.
- Whether a saved world gets new hollows is an open question for whoever builds the first.
- Zombies walk straight (D-4CAVBY52XNUR55NB), so they will crowd over a mine and not come in.
