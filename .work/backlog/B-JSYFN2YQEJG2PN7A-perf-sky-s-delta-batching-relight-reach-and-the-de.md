---
created: 2026-12-05
---

# B-JSYFN2YQEJG2PN7A Perf: sky's delta batching and relight reach

## Why
Performance work. Sky's costs are measured and in budget on rob1, but each has a margin or a growth worth revisiting.

## Notes
- Deltas go one datagram per changed top, about 57 bytes each. The 1.4 Mbit/s burst was measured before the desk was capped (D-6SOY4R5SXJMLFWWL, 24 a tick: about 330 kbit/s at most by arithmetic). Batch per column only if a measured burst exceeds the downlink budget once B-2A7BOWBMRMBGMAOP sets it; B-Z66SR4LIKVJH2G75's denser pattern is the load to measure with.
- One edit relights every followed chunk its light reaches: 27 mesh jobs, about 25 ms of worker time on rob1. It grows with the view.
