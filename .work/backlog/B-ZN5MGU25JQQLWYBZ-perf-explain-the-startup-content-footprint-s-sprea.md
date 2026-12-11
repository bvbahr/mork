---
created: 2026-12-11
---

# B-ZN5MGU25JQQLWYBZ Perf: explain the startup content footprint's spread without heap preconditioning on the reference machine

## Why
task/footprint-touch (U-RLS6PRWW5LLKIZRP) measured the startup content footprint on the reference machine at 451f785a without heap preconditioning at 13.0, 15.4 and 39.9 ms (all runs valid), against a steady 11.7 to 12.1 ms with it, and could not attribute slice/cache's 14.81 to 19.11 ms delta.

## Notes
- Separate first touch from other startup effects (allocator state, warm caches, CPU clock) before attributing the delta; the 39.9 ms run is unexplained.
- The instrument is on branch task/footprint-touch at 451f785a; logs on the shelf, U-RLS6PRWW5LLKIZRP/.
- Pulled when launch-to-first-frame or the footprint matters to a budget.
