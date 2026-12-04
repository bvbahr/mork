---
date: 2026-12-04
read_if:
  - you write or read a bench of a concurrency pattern
refs:
---

# L-UVVRLFLXIHEBBJCL A bench's zero-work number measures its own payload and reads until a baseline layer separates them

## Observation
The worker spike's first bench (spike/workers/scripts/bench.sh at 51974f1) reported the pattern's overhead at work=0, but that number mostly measured the synthetic payload generator and the client reading every byte; the review found it, and a constant-fill, no-read baseline changed both the numbers and the diagnosis (the queue lock was not the limit). Whole-process CPU and summed lock waits could not then tell lock contention from condvar wakes either.

## Why it matters
A pattern's cost has to be measured against a layer that does nothing else, and a cause has to be measured on the thread it is blamed on, or the bench confirms whatever story comes first.
