---
created: 2026-12-12
---

# B-IIHVR5MQMSTQB5DQ Perf: isolate UI plus post GPU time

## Why
The 1 ms UI plus post GPU share has no isolated timer. The 1.935 ms whole-screen p99 in U-25AUAKLX5ZM3LGZ3 includes world-target work and blitting. Neither the UI CPU scope nor subtraction of unrelated p99s measures this share.

## Notes
Perf: isolate UI plus post GPU time in play and on the UI screen (client/src/gpu.h). Record the render and UI resolutions: a 720p run does not establish native-1080p UI performance.
