---
created: 2026-12-10
---

# B-FMXAUQXJ4VPGVLQ7 perf: the client reads 0 bytes of GPU memory on the reference machine's Radeon, so the GPU-memory budget measures nothing there

## Why
task/trial-rungs' view trial on rob1's Radeon (radeonsi through DRI_PRIME) read 0 bytes of GPU memory at every rung, so D-CBCY4M2MH23FPM7A's 1 GiB GPU-memory budget is judged on a reading that measures nothing on the machine that judges it.

## Notes
The reading is client/src/platform.c#gpu_memory_bytes (DRM fdinfo of the process's clients); with DRI_PRIME the render node may be the second GPU's and its fdinfo may lack the keys read. Either read the right node's keys or report `gpu memory unknown` (tools/harness/src/trial/logs.rs reads that as unknown, not zero). Trials' logs: task/trial-rungs' Evidence.
