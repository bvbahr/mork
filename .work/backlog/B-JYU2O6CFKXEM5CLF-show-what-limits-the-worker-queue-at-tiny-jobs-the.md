---
created: 2026-12-04
---

# B-JYU2O6CFKXEM5CLF Show what limits the worker queue at tiny jobs, then cut it

## Why
perf. On rob1 the worker pattern alone fell from 868k to 474k slots/s as workers went from 1 to 8 at near-zero job cost. The bench cannot tell the client's per-request condvar wake (std's notify_one always issues futex_wake) from lock contention: its CPU numbers are whole-process and the API thread's lock wait is not printed.

## Notes
Measure the client thread's own user and kernel CPU (RUSAGE_THREAD), print the API thread's lock wait, and A/B a notify that skips when no worker sleeps. Then batch submits, spin-then-park, or per-worker rings (was B-V6FXPYTWGAF4PKO4) if it matters for real job sizes. Relates to D-AHGQ7ATNXARUGNTS, whose single mutex-and-condvar queue is the chosen design until a measurement shows it contending; at the shipped view's walk on rob1 mesh jobs read p50 0.7 ms with no contention seen.
- MAX_WORKER_THREADS (8) in core content is set from this item's numbers, although the cause is not yet shown.
- Since task/pump-cpu, `timing pump` is thread CPU and no longer contains this lock wait.
