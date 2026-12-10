---
date: 2026-12-10
read_if:
  - adding per-frame work over the seen terrain pages
  - choosing which perf run judges a client change
refs:
  - client/src/terrain.c#list_seen
---

# L-YI4MHUBTJH6IPEKV Judge a culling or ordering change's CPU cost on a wide view, not only close ones A per-frame comparison sort of the seen pages cost the frame thread about 2.5 ms at p99 in the frame run's wide views and was invisible in walkers' close views, where few pages are seen. Ordering by ring of chunks (a counting pass) costs nothing measurable.

## Observation
TODO: what was discovered, as a cue (where to look via `refs`), not a description of the code.

## Why it matters
TODO: what it changes for future work, and when it would stop being true.
