---
created: 2026-12-11
---

# B-FOYAMUIRWG6ZJ7LT perf: the GPU memory budget is judged by no run on the reference machine

## Why
The reference machine renders on a PRIME offload (radeon) whose DRM descriptor is not in the client's fdinfo, so every run reads `gpu-memory` unknown and the 1 GiB budget (D-CBCY4M2MH23FPM7A) goes unjudged. Read the radeon driver's own figures instead; whether to, or to accept the gap, is the owner's call on the budget. From slice/test-shape (U-ZNOMEY6DKQTPHO2G).

## Notes
TODO
