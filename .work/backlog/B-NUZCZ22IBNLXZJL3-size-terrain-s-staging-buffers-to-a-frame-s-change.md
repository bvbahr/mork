---
created: 2026-12-04
---

# B-NUZCZ22IBNLXZJL3 Size terrain's staging buffers to a frame's changes

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The staging buffers match the whole page store, about 25 MiB of GPU memory more at 32,768 pages. The spike staged one frame's changes; a budgeted upload needs a deferred retire of the staging ranges.
