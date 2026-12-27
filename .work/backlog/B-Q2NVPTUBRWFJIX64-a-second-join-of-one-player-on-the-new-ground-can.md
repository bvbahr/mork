---
created: 2026-12-27
---

# B-Q2NVPTUBRWFJIX64 A second join of one player on the new ground can run out of patience

## Why
On the new ground a player whose own second connection takes over their seat waits for a free slot and for the squares under them. Someone else can take the free slot while the squares are missing, and the player then waits for a slot twice: 108 ticks, where the start allows a request 100 (`join_patience_ms`). They are turned away and have to connect again. A host that runs at half its rate isn't covered by the start's check either. Found by the review of task/squares-in-sim's step 4, which stopped promising it.

## Done-when
- a second join of one player, on a full server where another takes the first free slot, is seated within its patience, shown by a test at the slowest pace the start allows. Either the start's check asks for `4 x players x P + K` ticks and twice the wait for a slot, or a slot is kept for whoever waits for squares
- what a host at half its rate does to a join is written down where the patience is checked

## Notes
TODO
