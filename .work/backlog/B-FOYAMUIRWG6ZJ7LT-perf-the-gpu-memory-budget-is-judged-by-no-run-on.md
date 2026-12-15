---
created: 2026-12-11
---

# B-FOYAMUIRWG6ZJ7LT perf: the GPU memory budget is judged by no run on the reference machine

## Why
The reference machine renders on a PRIME offload (radeon) whose DRM descriptor is not in the client's fdinfo, so every run reads `gpu-memory` unknown and the 1 GiB budget (D-CBCY4M2MH23FPM7A) goes unjudged. Read the radeon driver's own figures instead; whether to, or to accept the gap, is the owner's call on the budget. From slice/test-shape (U-ZNOMEY6DKQTPHO2G).

## Notes
- Merged from B-FMXAUQXJ4VPGVLQ7 (2026-12-10; overarching review 36, finding 5): task/trial-rungs' view trial on the reference machine's radeon (radeonsi through DRI_PRIME) read 0 bytes at every rung (trials' logs: task/trial-rungs' Evidence). The reading is client/src/platform.c#gpu_memory_bytes. Of its two remedies, reporting `gpu memory unknown`, which tools/harness/src/trial/logs.rs reads as unknown, not zero, shipped in slice/test-shape's step 6 fixes; reading the right node's keys is this item.
- Deferred pending the owner (2026-12-15 backlog cull): reporting unknown (client/src/report.c) does not judge the GPU memory budget; whether to accept that no run judges it on the reference machine is the owner's call.
