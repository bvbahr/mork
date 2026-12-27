---
created: 2026-12-27
---

# B-6EAI2JRMOO2XME3D The worst batch of map squares says what it does not price, and three small faults beside it

## Why
The check of task/map-squares' step 4 left four small faults with no cost today (the shelf's `briefs/map-squares-step4-verify-astra.md`, with the lead's ruling). Each could mislead whoever next changes how a map square is made. The code is on the new ground's branch.

## Done-when
- the verdict line of `map_squares::worst_batch` says that it is the measured batch, and names the rows that fall short of their caps (they are reckoned to bring 94 ms to about 121 of 133)
- `NOT_IN_BATCH` in `core/src/world/map/worst_batch.rs` no longer names `LoneSelector`, which doesn't exist: the choice of a variant already runs in the batch
- the batch's witness compares `full_bores` too
- `Handover::done_within` in `server/src/handover.rs`, which only tests use, doesn't wait without a limit for a slot's lock that a stuck worker holds

## Notes
TODO
