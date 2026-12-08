---
created: 2026-12-04
---

# B-CTMK6BEQ2XTF4SEV Cull terrain by chunk, not by page

## Why
Culling runs on the main thread inside terrain-upload, a system held to 3 ms (D-CBCY4M2MH23FPM7A); testing every page instead of every chunk does about 2.7 times the tests, and the count grows with the view.

## Notes
perf. terrain_cull tests every live page's chunk box: 0.55 ms of terrain-upload at 6 chunks, 1.07 ms at 9 on rob1. A chunk holds 2.7 pages on average, so testing chunks and emitting their pages cuts the tests by that factor.
- Re-measure first: slice/fit's page face mask and its whole view distance, now on main, changed both the page count and the culling.
