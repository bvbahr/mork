---
created: 2026-12-10
---

# B-KUWWNEWBO6MQD4L5 Further cuts to CI's test time, if the margin is wanted wider

## Why
After task/ci-margin the non-drawn steps run near 77 s of 105. Open cuts: the dig builders' seconds of building, and the leave-and-join scenario's two warm-ups (whose doc speaks of network buffers, though it counts only the sim and generation threads). Each saves about a quarter of its seconds on the Rust step (L-UFLJ4CIJEFEELKTO).

## Notes
From task/ci-margin's harvest. Not done either: nextest's thread count on CI (tests wait on ticks, so cores idle, but more slots load the wall-time counters B-LCRKFUSRH743OFQ5 holds).
