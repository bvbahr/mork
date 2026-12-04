---
created: 2026-12-04
---

# B-32BZUWP7VQ3M5PNZ Chunk unloading and occlusion culling

## Why
The chunk-light spike never unloads: core and GPU page pools only grow (40k pages at the end of a flight). A cave view still draws 455 chunks. On rob1 the camera pass is 6.4 ms p50 for about 1.2M quads, which a 60 Hz budget on the reference cannot carry beside actors.

## Notes
perf. Unload by interest distance with a high-water budget; occlusion culling (cave and indoor views) and coarser far meshes are the levers on the GPU side. Measure on rob1 (D-ZS43UVPNS5JBWJAV).
