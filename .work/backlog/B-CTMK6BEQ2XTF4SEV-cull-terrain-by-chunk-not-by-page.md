---
created: 2026-12-04
---

# B-CTMK6BEQ2XTF4SEV Cull terrain by chunk, not by page

## Why
TODO: the need or problem, and who has it.

## Notes
perf. terrain_cull tests every live page's chunk box: 0.55 ms of terrain-upload at 6 chunks, 1.07 ms at 9 on rob1. A chunk holds 2.7 pages on average, so testing chunks and emitting their pages cuts the tests by that factor.
