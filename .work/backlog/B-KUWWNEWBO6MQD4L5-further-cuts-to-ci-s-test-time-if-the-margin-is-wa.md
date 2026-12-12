---
created: 2026-12-10
---

# B-KUWWNEWBO6MQD4L5 Further cuts to CI's test time, if the margin is wanted wider

## Why
After task/ci-margin the non-drawn steps run near 77 s of 105. Open cuts: the dig builders' seconds of building, and the leave-and-join scenario's two warm-ups (whose doc speaks of network buffers, though it counts only the sim and generation threads). Each saves about a quarter of its seconds on the Rust step (L-UFLJ4CIJEFEELKTO).

## Notes
From task/ci-margin's harvest. Not done either: nextest's thread count on CI (tests wait on ticks, so cores idle, but more slots load the empirical margins D-XZPKTZAKR3B25SHE names).
- Since six test-threads (task/suite-headroom, U-IXPNAXXWYP56L62F) the Rust step is bound by its longest tests, not the sum of seconds (L-UFLJ4CIJEFEELKTO), so cuts to many small tests' seconds no longer save a quarter of them on the step.
