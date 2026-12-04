---
date: 2026-12-04
read_if:
  - you time a frame, a draw or a GPU call
refs:
  - client/src/gpu.c#gpu_report
---

# L-BPTSVAKYFEEHHH7C Mesa's vsync wait lands inside the next frame's first GPU call, and llvmpipe answers its first time query with a timestamp

## Observation
On Mesa the swap returns at once and the frame waits for vsync inside the next frame's first GPU call (here sokol_debugtext's buffer update). llvmpipe answers a context's first GL_TIME_ELAPSED query with a raw timestamp. A screen in DPMS off holds presentation to about once a second. On rob1's radeonsi a GPU timestamp pair around an upload made before the pass caught the wait too (p99 14.1 ms against 17 µs p50); after the pass's clear it did not.

## Why it matters
A wall-clock scope around drawing measures the screen, GPU spans and the uploads they time belong after the pass's clear, the first frame's GPU time must be discarded, and a run on a sleeping screen measures nothing.
