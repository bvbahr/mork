---
date: 2026-12-10
read_if:
  - comparing mesh_job::bench, or any micro-benchmark, between two builds
  - joins got slower and nothing in the change explains it
refs:
  - server/tests/world.rs#mesh_job::bench
  - core/src/world/light.rs#lay_slot
---

# L-OKVYIDJNZLCOUX5O The mesh-job benchmark moves several percent with code outside the mesh job

## Observation
On the reference machine, main's mesh-job benchmark fell about 8 % when task/kit merged, though kit changes no mesh code, while task/glow's build held steady across the same merge; before it, glow measured 5 % faster than main, after it 3 % slower. The gap moved by more than the change it was meant to measure.

Two builds of one and the same commit differ too (2026-12-28): a chunk with a house took 122.5 and 129.7 µs at the median, while two runs of either build differed by 0.4 µs.

Once it was far more (task/client-squares, 2026-12-28). A mesh job cost a quarter more in one build than in another whose source for it was the same, and in one trial of 20 joins a side the view was playable 136 ms later and settled about 360 ms later. A cheaper `LightVolume::lay_slot` cured the joins. What had caused it was never found, and `mesh_job`'s benches didn't show it, as they find their chunks in a way of their own.

## Why it matters
A single interleaved A/B of this benchmark cannot tell a change of a few percent from code layout. When a gap is under about ten percent, compare interleaved runs against a third build (main rebuilt with an unrelated change) before reading it as the change's cost. A larger gap can be layout too, so where the mesh job got dearer look at joins as well, many a side.
