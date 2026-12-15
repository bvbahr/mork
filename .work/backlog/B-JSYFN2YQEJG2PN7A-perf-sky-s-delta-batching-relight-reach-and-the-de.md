---
created: 2026-12-05
---

# B-JSYFN2YQEJG2PN7A Perf: one edit's relight reach

## Why
Performance work. One edit relights every followed chunk its light reaches: 27 mesh jobs, about 25 ms of worker time on the reference machine. It is in budget, but it grows with the view.

## Notes
- The delta-batching half of this item moved to B-2A7BOWBMRMBGMAOP (2026-12-15 backlog cull): it is a bandwidth question, this one a worker/mesh cost.
