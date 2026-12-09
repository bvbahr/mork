---
date: 2026-12-07
read_if:
  - you read or compare a timing measured on rob1
refs:
  - tools/harness/src/stamp.rs#others
---

# L-KJ3JEKDUXOPNVGSC rob1 timing runs are dominated by other users' load bursts

## Observation
Percentiles from rob1 swing with bursts from other projects on the shared host (another project's node process took 4.5 cores during fit); the stamp's others line counts the CPU-seconds the rest of the machine used during the run.

## Why it matters
Read the stamp's others before trusting a percentile, and repeat a run taken during a burst.
