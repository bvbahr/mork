---
created: 2026-12-10
---

# B-UGYA4PUMRKLWXL5L The spawn search re-derives the surface per voxel

## Why
perf: column_top reads each voxel through block_at, which re-derives the surface and the plot every read; a per-column path could cut it by about two thirds. Joins are rare and bounded by pending_joins, so it was left.

## Notes
From task/spawn-standing (deb15, release, under load): about 52 us a join at p50, at most ~0.3 ms; ~2.3 ms for the 8 joins a tick admits against the 8 ms p99 budget. Not measured on the reference machine.
