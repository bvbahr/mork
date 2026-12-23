---
date: 2026-12-07
read_if:
  - you compare client or server timings between rob1 runs
refs:
  - tools/harness/src/machine.rs
---

# L-B4FDU6J4UGHQGRBS Compare rob1 runs only at the same CPU governor

## Observation
On the powersave governor rob1 idles at 800 MHz and client CPU timings read about double the performance-governor runs (frame p50 1.47 ms against 0.64).

## Why it matters
A doubled timing between runs can be the governor, not the code; every measured run counts on performance alone since 2026-12-23 (D-4DCUEZRCVRYPM5K4), so figures from before then, read on powersave, are no baseline for it.
