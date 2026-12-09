---
created: 2026-12-09
priority: '3'
---

# B-CNQQGNPQCVBJPYZ4 perf: measure what the workers' queue counters cost submit

## Why
perf (task/trial-driver). The workers' queue counters (core/src/workers.rs `refused`, `most_out`) cost each `submit` one more relaxed load and a branch, a store only when the high-water rises, and a load and a store on each refusal; no read-modify-write, as the API thread alone writes them. Their cost is unmeasured.

## Notes
Measure `submit`'s cost with and without them on the reference machine's view trial (the pump's timing at 160 m, where the queue is full and refusals run to thousands a run), or show it inside the pump's noise.
