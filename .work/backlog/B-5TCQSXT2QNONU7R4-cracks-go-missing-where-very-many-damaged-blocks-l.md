---
created: 2026-12-30
---

# B-5TCQSXT2QNONU7R4 Cracks go missing where very many damaged blocks lie on corners of chunks

## Why
The client has room for the cracks of 128 chunks (`MORK_CRACKED_CHUNKS`, `core/src/crack_grids.rs`), counted as two for each of the 64 cracks it shows. On natural ground a cracked block marks its slivers too, and at a chunk's corner those lie in more than two chunks. When the room runs out, `write_sorted` leaves out the chunks last in order without a word, so damaged blocks there show no cracks.

It takes very many damaged blocks on corners of chunks at once, so play hardly meets it.

## Done-when
- 64 cracked blocks, each on a corner of its own chunks with slivers on every side, all show their cracks in a test, or those left out are the farthest from the player

## Notes
- More grids cost 1 KiB each, in memory and on the graphics card.
- Leaving out the farthest first needs no more room: the cracks come with their distance (`core/src/cracks.rs`).
