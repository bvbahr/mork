---
created: 2026-12-04
---

# B-F6MSKIKCY23PY5YI Generate a chunk's first edit off the sim thread

## Why
The desk's first edit of a chunk the sim does not hold generates it on the sim thread, and it is the tick's largest single cost (5.0 ms of the 8 ms tick on rob1). Many first edits in one tick would overrun it.

## Notes
perf. Builds copy from the sim-resident chunks (server/src/residency.rs) since dig; only the desk's first edit of an unheld chunk still generates on the sim thread, under its cap (rob1: p50 about 70 us, p99 about 280 us a chunk). Generate it on the pool before the edit applies.
