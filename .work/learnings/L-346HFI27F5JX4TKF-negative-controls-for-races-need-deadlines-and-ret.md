---
date: 2026-12-04
read_if:
  - you write a negative control or a mid-write test against worker threads
refs:
---

# L-346HFI27F5JX4TKF Negative controls for races need deadlines and retries on a loaded host, and must not plant sentinels a worker may still touch

## Observation
The worker spike's TSan control (spike/workers/client/harness.c at 51974f1) spun waiting for a Writing state and hung for minutes when the worker passed from Queued to Ready between two looks; mid-write tests missed their window on a host at load 40–50. A first early-close control that poisoned the block crashed a worker still holding a pointer into it, so the control checks for changes after Closed instead.

## Why it matters
A control that hangs or crashes on its own proves nothing; every wait on another thread's state needs a deadline, a missed window is a retry, and a control's own probing must not be the fault it detects.
