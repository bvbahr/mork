---
created: 2026-12-09
---

# B-YF6BHECZFXU3SG3C Further cuts to CI's rust tests step, each checked first

## Why
CI's rust tests step reads 59.8 s and 61.6 s (runs 48290217350 and 48292363771), set by the sum of about 240 s of tests over four threads, no longer by a tail; the counted suite reads 74-76 s of D-4DCUEZRCVRYPM5K4's 105 s. An order by hand only moves the tail, so the next room comes from cutting a test's own wall time, and each candidate below is checked first to keep what its test proves.

## Notes
perf. From task/tick-paced (U-ADI4DBX237KTDC6O).
- The allocation tests' 4 s warm-ups (`WARM_UP`, server/tests/allocation.rs), sized for the transport's buffers: the leave-and-join test pumps it twice, 8 of its 12 s, though it does not judge the transport; whether the sim and generation threads need that span before and after a join is unshown. The steady test pumps it once.
- The roofs at 60 Hz: each laying is paced by the desk's cap a tick (171 ticks at 30 Hz, the two roof scenarios 17-18 s each on CI); check first that nothing they assert is tied to 30 Hz.
