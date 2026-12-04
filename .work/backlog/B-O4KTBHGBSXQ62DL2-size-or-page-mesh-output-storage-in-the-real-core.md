---
created: 2026-12-04
---

# B-O4KTBHGBSXQ62DL2 Size or page mesh output storage in the real core

## Why
perf. The worker spike's fixed 64 KiB mesh slots were about 79% unused (chunks about 48%), so memory per session is mostly empty capacity.

## Notes
Measure real mesh sizes from slice 4's streamed world on rob1, then choose fixed slots sized by content or a paged pool; within the client memory budget of D-CBCY4M2MH23FPM7A.
