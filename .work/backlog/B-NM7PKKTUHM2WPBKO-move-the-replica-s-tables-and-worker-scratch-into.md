---
created: 2026-12-04
---

# B-NM7PKKTUHM2WPBKO Move the replica's tables and worker scratch into the blocks

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The replica's entries, position index, owner map and free slots, and each worker's scratch, live on the Rust heap outside any footprint, against D-VJ4AJBXXRDPTBKNA. Lay the replica out in the session block and the scratch in the process block, guarded by the counting-allocator test (B-JUPNBGEG5QL32I2A).
- The interest slice laid the replica's tables in the session block (replica::Tables), under the allocation scenario in server/tests/interest.rs. What is left here is each worker's scratch, for the process block.
