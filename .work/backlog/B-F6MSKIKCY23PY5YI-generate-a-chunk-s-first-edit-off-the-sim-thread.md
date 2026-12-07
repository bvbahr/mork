---
created: 2026-12-04
---

# B-F6MSKIKCY23PY5YI Generate a chunk's first edit off the sim thread

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The first edit of an unedited chunk generates it on the sim thread (rob1: p50 about 70 µs, p99 about 280 µs). Fine while edits are few; slice 6c's digging puts many first edits in one tick. Generate on the pool before the edit applies, with B-TNUSO73AGY5D2FU2's resident chunks.
- From dig (2026-12-07): builds copy from the residency now; only the desk's first edit of an unheld chunk still generates on the sim thread, under its cap, and it stays the tick's largest single cost at 5.0 ms. Narrow it to that case.
