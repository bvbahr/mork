---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - Each meshing worker's scratch (light volume, actor box, mesher cells, quads, pages, tops) is laid in the process block, and none of it is on the Rust heap
  - The counting-allocator test holds a worker to no heap allocation after start, and fails on the scratch as it was
  - The client's stated footprint includes the scratch, its size stated from the footprint and scaled by the worker count of content
  - Meshing and lighting give the same output, at no measurable cost in time
---

# task/worker-scratch

## Purpose
Everything the client's core owns lies in its fixed blocks, so that its stated memory total is the whole of it.

## Scope
In: the scratch of each meshing worker laid in the process block, counted in the footprint, and held there by the counting-allocator test.
Out: how workers mesh and light, the kinds of job, and any budget.

## Context & constraints
D-PSG42SGCEEZ762OS (static allocation) is a cornerstone and stands. Light's types are already generic over their store.

### Origin
Promoted from backlog: B-YPZKNWQ6F4WOIWVI The last Rust-heap table moves into its block: worker scratch

### Why
Each meshing worker's scratch lives on the Rust heap outside every footprint, so the client's stated total (D-VJ4AJBXXRDPTBKNA, D-CBCY4M2MH23FPM7A) is short by it and it is not frozen. The frozen session block is meant to hold everything mork owns of a session. History: capi's table of remote actors (capi/src/remotes.rs) was the other such table until told 4c laid it in the session block; worker scratch alone remains.

### Notes
perf. Each meshing worker allocates a LightVolume, a Mesher and quad buffers on the Rust heap (core/src/workers.rs). Lay them in the process block, guarded by the counting-allocator test. The replica's own tables moved into the session block with the interest slice (was B-NM7PKKTUHM2WPBKO).
- Merged from B-MNF7EVJPOPT7P4UI: capi's remote-actor table (capi/src/remotes.rs, `Vec<Remote>`) is laid in the session block, sized from the announced actor cap, and held by the counting-allocator test. Its datagram half was done: every message at its fullest is held to the datagram by a test (core/src/protocol.rs, every_datagram_message_at_its_fullest_fits_a_datagram).
- Overarching review 28 (finding 6): since task/glow each worker's scratch also holds an ActorBox (core/src/world/light.rs#ActorBox, made in core/src/workers.rs's Scratch), whose buffers are ACTOR_BOX_SIDE cubed voxels of block ids, sources, and the flood's opaque, light and two waves, so it adds to every worker's heap beside its LightVolume and is in no footprint either. The earlier 'about 2 MB' a worker predates it and is dropped: the move states the scratch's size from its footprint. Meanwhile task/glow-shade's (U-YDHYHDBS33R24GMJ) memory line should state the box's share.
- 2026-12-15: the remote half (capi's remote table in the session block) is taken by slice/told (U-O6ZRFZEWIYDI3LLB, step 4c); the meshing workers' scratch stays here.


## Next
Merged at 0a2a8ca1, main's CI 51167573034 green. Closing.

## Evidence
- Merged at 0a2a8ca1 (branch CI 51164110352, tree 0badc98621e7). The named suite passed 3 of 3 on it. Suite on the branch 1985 passed, 22 skipped.
- In the block: `Scratch::lay` (core/src/workers.rs) takes the volume, actor box, mesher cells, quads, pages and tops from the process block; `mesh`, `light` and `worldgen` are made in a `Store`, and nothing of a worker's is on the heap.
- The allocation test runs every kind of job for a worker's whole life under the counting allocator and holds it to none; it fails on the scratch as it was, and checks that each job wrote its output (verification of the review).
- Stated: 3,036,736 bytes a worker, scaled by content's worker count. With two, the process block goes from 1,565,696 to 7,639,168 bytes and the frozen total from 33,488,512 to 39,561,984.
- Output unchanged: the hashes of the meshes and light are identical. Time: 40 paired runs alternated on one core of gpc21, p50 3 us lower and mean 3 us higher of about 800.
- Review FIX FIRST 2, both closed by the verification (briefs/worker-scratch-* of the shelf).

## Harvest
- [x] learning: making a hot function generic over its store changed what was inlined and cost 2.6 %, seen only with alternated runs pinned to a core
- [x] backlog: no committed bench times a worker's mesh job on sloped ground
