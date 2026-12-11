---
date: 2026-12-10
read_if:
  - adding per-frame work over the seen terrain pages
  - choosing which perf run judges a client change
refs:
  - client/src/terrain_cull.c#terrain_cull_list
---

# L-YI4MHUBTJH6IPEKV Judge a culling or ordering change's CPU cost on a wide view, not only close ones

## Observation
A per-frame comparison sort of the seen pages cost the frame thread about 2.5 ms at p99 in the frame run's wide views, and nothing visible in walkers' close views, where few pages are seen. Ordering by ring of chunks, a counting pass, costs nothing measurable.

## Why it matters
Walkers alone judges GPU-side changes well but hides per-page CPU work; run the frame run's wide views too before accepting work that scales with pages seen.
