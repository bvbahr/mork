---
date: 2026-12-11
read_if:
  - the terrain step or its cull goes over its frame budget
  - adding per-frame work over the live terrain pages
refs:
  - client/src/terrain_cull.c#terrain_cull_list
  - capi/src/timings.rs
---

# L-HG74MGKXZUORH7OS The terrain step's CPU is its cull walking every live page, and that walk grows faster than the pages

## Observation
On the reference machine the terrain step's spikes over 3 ms were its cull, not the pages copied (under 160 µs, bounded by the pump's completions): `list_seen`, the page-by-page cull the sector cull replaced, tested every live page every frame, about 30 µs a thousand pages at the median frame's 11,500 and about 90 at the 128 m view's wide end of 22,000, about 2 ms at p99. At most a third of the walked pages are seen. Inlining or unbranching the box test, walking in page order or carrying facings moved nothing in a benchmark; testing each chunk once saves at most the box tests that repeat a chunk.

## Why it matters
The cull's cost is set by how many pages it rejects, which grows with the view, so only a test that rejects whole regions at once (the sector cull, D-DHZVLWI4XB3733HL) bounds it; a loop tweak or a per-page saving does not. Judge any per-page work on a wide view (L-YI4MHUBTJH6IPEKV).
