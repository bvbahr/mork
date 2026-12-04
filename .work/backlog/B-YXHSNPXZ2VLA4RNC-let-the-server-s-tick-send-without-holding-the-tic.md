---
created: 2026-12-04
priority: '3'
---

# B-YXHSNPXZ2VLA4RNC Let the server's tick send without holding the ticker lock

## Why
perf. The tick loop holds the ticker lock while it sends to every client, so joins and stats reads wait on the slowest send, and the wait grows with players. Fine for the foundation's three sessions; the server's 8 ms p99 tick budget (D-CBCY4M2MH23FPM7A) is measured under the milestone's own load.

## Notes
Found in the foundation (U-WBPZQCAOQX7LXJMB). Snapshot what to send under the lock, send outside it; measure with many sessions on rob1.
