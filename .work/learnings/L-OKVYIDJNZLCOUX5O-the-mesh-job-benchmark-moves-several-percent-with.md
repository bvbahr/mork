---
date: 2026-12-10
read_if:
  - comparing mesh_job::bench, or any micro-benchmark, between two builds
refs:
  - server/tests/world.rs#mesh_job::bench
---

# L-OKVYIDJNZLCOUX5O The mesh-job benchmark moves several percent with code outside the mesh job

## Observation
On the reference machine, main's mesh-job benchmark fell about 8 % when task/kit merged, though kit changes no mesh code, while task/glow's build held steady across the same merge; before it, glow measured 5 % faster than main, after it 3 % slower. The gap moved by more than the change it was meant to measure.

## Why it matters
A single interleaved A/B of this benchmark cannot tell a change of a few percent from code layout. When a gap is under about ten percent, compare interleaved runs against a third build (main rebuilt with an unrelated change) before reading it as the change's cost.
