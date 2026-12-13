---
created: 2026-12-10
---

# B-KUWWNEWBO6MQD4L5 Further cuts to CI's test time, if the margin is wanted wider

## Why
After task/ci-margin the non-drawn steps run near 77 s of 105. Open cuts: the dig builders' seconds of building, and the leave-and-join scenario's two warm-ups (whose doc speaks of network buffers, though it counts only the sim and generation threads). Whether a cut saves the step's time depends on whether the test is among the longest, since overlapping waits bound the step by its longest tests (L-UFLJ4CIJEFEELKTO).

## Notes
From task/ci-margin's harvest (and absorbing duplicate B-YF6BHECZFXU3SG3C's `allocation.rs` `WARM_UP` and 60 Hz roof candidates). The thread count is done: the suite profile runs six tests at once (task/suite-headroom, U-IXPNAXXWYP56L62F, `.config/nextest.toml`), and the follow-up flake hunt closed at 050cb5cd. So a cut to a short test's seconds no longer saves a fraction of them on the step, and the cuts above (dig builders, `allocation.rs` `WARM_UP`, 60 Hz roofs) are worth it only if their tests are among the longest.
