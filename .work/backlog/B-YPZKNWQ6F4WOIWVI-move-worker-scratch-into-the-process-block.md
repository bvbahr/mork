---
created: 2026-12-04
---

# B-YPZKNWQ6F4WOIWVI The last Rust-heap table moves into its block: worker scratch

## Why
Each meshing worker's scratch lives on the Rust heap outside every footprint, so the client's stated total (D-VJ4AJBXXRDPTBKNA, D-CBCY4M2MH23FPM7A) is short by it and it is not frozen. The frozen session block is meant to hold everything mork owns of a session. History: capi's table of remote actors (capi/src/remotes.rs) was the other such table until told 4c laid it in the session block; worker scratch alone remains.

## Notes
perf. Each meshing worker allocates a LightVolume, a Mesher and quad buffers on the Rust heap (core/src/workers.rs). Lay them in the process block, guarded by the counting-allocator test. The replica's own tables moved into the session block with the interest slice (was B-NM7PKKTUHM2WPBKO).
- Merged from B-MNF7EVJPOPT7P4UI: capi's remote-actor table (capi/src/remotes.rs, `Vec<Remote>`) is laid in the session block, sized from the announced actor cap, and held by the counting-allocator test. Its datagram half was done: every message at its fullest is held to the datagram by a test (core/src/protocol.rs, every_datagram_message_at_its_fullest_fits_a_datagram).
- Overarching review 28 (finding 6): since task/glow each worker's scratch also holds an ActorBox (core/src/world/light.rs#ActorBox, made in core/src/workers.rs's Scratch), whose buffers are ACTOR_BOX_SIDE cubed voxels of block ids, sources, and the flood's opaque, light and two waves, so it adds to every worker's heap beside its LightVolume and is in no footprint either. The earlier 'about 2 MB' a worker predates it and is dropped: the move states the scratch's size from its footprint. Meanwhile task/glow-shade's (U-YDHYHDBS33R24GMJ) memory line should state the box's share.
- 2026-12-15: the remote half (capi's remote table in the session block) is taken by slice/told (U-O6ZRFZEWIYDI3LLB, step 4c); the meshing workers' scratch stays here.
