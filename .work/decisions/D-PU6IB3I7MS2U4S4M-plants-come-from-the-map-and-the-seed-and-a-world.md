---
status: accepted
importance: structural
date: 2026-12-30
read_if:
  - you change how trees and rocks are placed, broken, saved or sent
refs:
  - core/src/world/plants/mod.rs#ColumnPlants
  - core/src/world/plants/removal.rs#PlantRemovalStore
---

# D-PU6IB3I7MS2U4S4M Plants come from the map and the seed, and a world keeps only which are gone

## Context
The new map's trees, bushes and rocks stop bodies, hide people and can be felled. There are far too many of them to store or send one by one.

## Decision
- Plants come from the map and the seed, on the server and on each client by itself. The only lasting change to them is which are gone: a world saves that and nothing else, and a client needs no more to know which plants stand.
- Trees have bare round trunks, and zombies and players both break trees and rocks from the start (the owner, 2026-12-25). An ordinary zombie doesn't break a boulder (the owner, 2026-12-26).
- What is felled stays felled.
- A standing plant can be damaged too. The server tells clients the stage and the side of the blows (`Cracks`, and `Struck` to whoever struck), and saves neither (D-W534LTJ5CJ2BDDWG).

## Why
Where plants stand is never saved or sent, and a wood adds nothing to a save until somebody fells a part of it. What is sent of a standing one is its damage, while somebody strikes it. Both ends must then agree on every plant, which the pinned digests of the map hold across platforms. Turned down: storing plants as blocks, which would make square trunks and a store that grows with the land seen.

## Consequences
- A change of the rule that places plants makes other woods, so it needs a new `WORLDGEN_VERSION`, and worlds start anew.
- Boulders can be a lasting refuge from ordinary zombies.
