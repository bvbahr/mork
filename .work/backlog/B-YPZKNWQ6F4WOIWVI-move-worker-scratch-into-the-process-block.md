---
created: 2026-12-04
---

# B-YPZKNWQ6F4WOIWVI Move worker scratch into the process block

## Why
Each meshing worker's scratch, about 2 MB, lives on the Rust heap outside every footprint, so the client's stated total (D-VJ4AJBXXRDPTBKNA, D-CBCY4M2MH23FPM7A) is short by it and it is not frozen.

## Notes
perf. Each meshing worker allocates a LightVolume, a Mesher and quad buffers on the Rust heap (core/src/workers.rs). Lay them in the process block, guarded by the counting-allocator test. The replica's own tables moved into the session block with the interest slice (was B-NM7PKKTUHM2WPBKO).
