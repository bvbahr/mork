---
created: 2026-12-04
---

# B-YPZKNWQ6F4WOIWVI Move worker scratch into the process block

## Why
TODO: the need or problem, and who has it.

## Notes
perf. Each meshing worker allocates a LightVolume, a Mesher and quad buffers, about 2 MB, on the Rust heap (core/src/workers.rs), outside the footprint D-VJ4AJBXXRDPTBKNA wants every block sized by.
