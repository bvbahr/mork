---
created: 2026-12-27
---

# B-TWSXOT5KOSO4GAW2 Placing a player or a mob on the new ground allocates in play

## Why
On the new ground, a player who is let in or respawns and a mob the desk places are stood by `StoreFacetGround` (`server/src/actors.rs`). For each placement it takes a chunk's scratch, a `BTreeMap` of the chunks' ground and the search's cells from the heap, on the sim's thread and in play. The project's rule is that pools are sized from declared capacities and nothing is allocated after the start. Found by the review of task/squares-in-sim's step 5a; older than that step.

## Done-when
- placing a player (join, rejoin, respawn) and a mob on the new ground allocates nothing after the start, shown by the counted window of `server/tests/allocation.rs` on new ground
- it is done before the new ground goes to main

## Notes
TODO
