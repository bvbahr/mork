---
created: 2026-12-09
priority: '3'
---

# B-YJNWLJNVBZNCWEA4 perf: the trial driver's poll walks the supervisor's subtree, not all of /proc

## Why
perf (task/trial-driver). The driver finds a rung run's processes by reading every process's /proc stat on each pass: 7.4 to 9.6 ms of CPU a pass on the reference machine, a pass every 250 ms (tools/harness/src/trial/rung.rs `POLL`), and every 20 ms while ending a run. The stamp counts it among others' share, about 3 % of one thread.

## Notes
Read less with the same coverage and cadence, e.g. walk only the supervisor's subtree through /proc/<pid>/task/<tid>/children, which the kernel keeps for each thread (CONFIG_PROC_CHILDREN), falling back to the full scan where that file is absent. The loop's exit rests on the supervisor's end, not on a pass, so a cheaper pass changes no guarantee.
