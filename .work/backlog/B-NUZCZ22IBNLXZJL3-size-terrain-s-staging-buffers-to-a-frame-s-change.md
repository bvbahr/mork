---
created: 2026-12-04
---

# B-NUZCZ22IBNLXZJL3 Size terrain's staging buffers to a frame's changes

## Why
The staging buffers cost about 25 MiB of GPU memory against the client's 1 GiB on the reference machine (D-CBCY4M2MH23FPM7A), and they grow with the page count the view distance sets.

## Notes
perf. The staging buffers match the whole page store, as much GPU memory again as the pages the view distance derives (D-ZNEPML7YU2PGJMU4). The spike staged one frame's changes; a budgeted upload needs a deferred retire of the staging ranges.
