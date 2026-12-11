---
date: 2026-12-04
read_if:
  - you budget or optimise terrain drawing
refs:
  - client/src/terrain.c#terrain_cull
  - client/src/terrain_cull.c#terrain_cull_list
---

# L-GD2FKL5WRNUN7H5R Terrain cost on an old GPU is vertex invocations, so its budget is a count of pages drawn

## Observation
On rob1's Radeon VERDE the 9-chunk view distance drew 1.2M quad slots at 28.9 ms. Cutting the target to 320x180 barely moved it (27.4 ms), and a vertex shader that returns at once still read 23.9 ms. Pages are 90% full, so empty slots were a tenth of it; per-chunk frustum culling with the far plane at the fog's end cut it to 9.5 ms, and a 6-chunk view distance reads 4.35 ms. Across fit's viewpoints at 128 m terrain's GPU time followed the pages drawn: about 1.0 ms plus 1.17 us a page.

## Why it matters
On the reference GPU, fragment savings and slot packing buy little; what is not drawn is the lever, so culling, coarser far meshes and skipping runs that face away (D-ZNEPML7YU2PGJMU4) come before any shading work. Terrain's 7 ms share was a page count while whole pages were drawn, so a farther view or a denser mesh could be judged by the pages it drew before it was measured. The fit was made while the client drew whole pages; it now draws runs (D-ZNEPML7YU2PGJMU4), and the measured window reports live pages and runs drawn apart (task/runs-drawn), so the fit is re-made on runs drawn when the budgets are re-judged on the reference machine (B-34HS2RYG4D2XUCKU).
