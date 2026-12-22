---
phase: execute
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
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
