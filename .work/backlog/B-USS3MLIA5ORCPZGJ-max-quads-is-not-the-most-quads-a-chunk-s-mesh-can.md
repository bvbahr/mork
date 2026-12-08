---
created: 2026-12-08
priority: '2'
---

# B-USS3MLIA5ORCPZGJ MAX_QUADS is not the most quads a chunk's mesh can have

## Why
core/src/world/mesh.rs states MAX_QUADS as a checkerboard's VOLUME / 2 * 6, but `shows` keeps a face between two different non-opaque blocks, so a checkerboard of two such blocks shows every face of every block, twice that. The worker scratch is sized from it (core/src/workers.rs), so such a chunk grows a Vec after the freeze, against D-PSG42SGCEEZ762OS, and content can build one.

## Notes
From the overarching review of 2026-12-08 (part 4). Size the bound for the worst case `shows` allows, or make the mesher refuse past it; test with a two-block checkerboard.
