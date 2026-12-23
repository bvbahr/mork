---
date: 2026-12-23
read_if:
  - making a hot function of the core generic
  - a server figure rises after a change to the core alone
refs:
  - core/src/world/worldgen.rs#Generator
  - core/src/world/light.rs#Store
---

# L-MWW4RVWMDU4CSUGF A generic body is compiled in the crate that names its type, away from the helpers it inlined

## Observation
The terrain generator took a type parameter for where its buffers lie. The client's copy is named in the core and stayed as fast, which is what was measured. The server's copy was then compiled in the server crate, where the small functions it calls for every voxel are no longer inlined: a chunk cost a third more, 98 us an edit against 74 (medians of six alternating runs on one host).

## Why it matters
Measure a change of the core in every crate that uses it. Keep the hot body free of type parameters, over borrowed buffers, and let the generic owner lend them.
