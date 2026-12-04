---
created: 2026-12-04
---

# B-QT3VLXEBVDOZI5X5 Quinn's receive path allocates on every datagram

## Why
TODO: the need or problem, and who has it.

## Notes
perf. Found by the instruments task's allocation test (server/tests/allocation.rs): about two allocations per datagram received, client and server. It is third-party heap, which D-NQZOY45L24TQMRQ7 names as an exception to bound; see B-7YKVF46JR7RUJEPJ.
