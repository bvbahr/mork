---
date: 2026-12-10
read_if:
  - you judge a frame-thread CPU cost of under a millisecond
refs:
  - client/src/carried.c
---

# L-TREXIWCPV5R5QWPQ A frame thread's CPU p99 on the reference machine moves by more than a tenth of a millisecond between rounds

## Observation
In task/glow-shade a 0.7 ms frame-thread p99 gap between one build and main, seen in two interleaved rounds, did not come again from the same build two rounds later (0 to 0.3 ms).

## Why it matters
A sub-millisecond cost is read from the mean, with a third build, not from a p99 gap.
