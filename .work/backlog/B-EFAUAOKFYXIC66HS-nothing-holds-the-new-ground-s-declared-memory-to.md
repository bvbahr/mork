---
created: 2026-12-28
---

# B-EFAUAOKFYXIC66HS Nothing holds the new ground's declared memory to what a whole server block takes

## Why
The memory a server of the new ground says it needs is checked part by part (`server/src/block.rs`, the sim's extra parts, the placing room, the square table), but no test compares the whole block's declared bytes with what it really takes from the heap on the new ground. A part nobody thought to list would go unseen. Found while building task/placing-room.

## Done-when
- one test holds the declared bytes of a new-ground block to what making it takes, and fails when a part is left out; or an existing test on main's ground is run on both contents at no more than a second

## Notes
One part is known to be left out (2026-12-28, by reading): the grounds of the loaded chunks and of the loads on their way. `Residency::bytes` and `Load::HEAP_BYTES` (server/src/residency.rs) don't count them, about 3.4 MB with eight players by reckoning. Only the total that the server prints is too low; the memory is taken once at the start as it should be.
