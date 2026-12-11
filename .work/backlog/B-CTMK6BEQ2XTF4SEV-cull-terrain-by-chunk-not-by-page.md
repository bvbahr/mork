---
created: 2026-12-04
---

# B-CTMK6BEQ2XTF4SEV Cull terrain by chunk, not by page

## Why
Culling runs on the main thread inside terrain-upload, a system held to 3 ms (D-CBCY4M2MH23FPM7A); testing every page instead of every chunk does about 2.7 times the tests, and the count grows with the view.

## Notes
perf. terrain_cull tests every live page's chunk box: 0.55 ms of terrain-upload at 6 chunks, 1.07 ms at 9 on rob1. A chunk holds 2.7 pages on average, so testing chunks and emitting their pages cuts the tests by that factor.
- Re-measure first: slice/fit's page face mask and its whole view distance, now on main, changed both the page count and the culling.
- Re-measured by task/terrain-spike (U-TXGDYQSKBDJBYEKG, its Evidence) on the reference machine: the cull is the terrain step's spike (3,075 of 3,133 µs), nearly all of it list_seen walking every live page each frame, up to 22,115 pages in 12,256 chunks at the 128 m view's wide end, about 30 µs a thousand pages at the median frame and 90 at the wide end. The 2.7 pages a chunk above is stale; terrain-spike's Harvest line for a cheaper cull goes into this item (review 37).
