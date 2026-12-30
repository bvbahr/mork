---
created: 2026-12-10
---

# B-YIFTV4QNLUXLC2ON perf: remember a spawn search's gapless columns, so a walled seat costs one candidate

## Why
task/spawn-next-column's search steps down a pillar one body-height at a time, so each walled candidate column costs about 0.2 ms (deb15 debug-ish, loaded): one pillar 0.52 ms, a body-wide pillar 1.06 ms, a fully walled seat 1.50 ms. A tick admitting up to 8 joins to a walled seat could reach about 12 ms against the 8 ms tick budget. Remembering columns with no gap tall enough over their ground would rule out later candidates that cover them.

## Notes
Not measured on the reference machine. Judge in the world scenario once slice/test-shape lands it.
- next-seat (owner, walled-seat-0) multiplies it: about 1.5 ms per walled vacant seat tried; with 8 players and seven walled vacant seats one join is about 10 ms, past the 8 ms tick. Options: remember gapless columns (this item), or cap the seats a tick searches and send the rest back to the gate for the next tick.
- Recommendation check (2026-12-10): admit_joins handles every waiting gate in one tick and each new-character join can search every vacant seat, so eight walled seats and eight pending joins are 64 searches in one tick (about 96 ms by extrapolating the loaded debug 1.5 ms; not a measured bound). The 1.5 ms is an observation off the reference machine, not a cap. A bounded-work next-seat, a search budget per tick resuming on later ticks, keeps the owner's policy.
- Absorbed B-UGYA4PUMRKLWXL5L: column_top reads each voxel through block_at, which re-derives the surface and the plot every read; a per-column path could cut it by about two thirds. From task/spawn-standing (deb15, release, under load): about 52 us a join at p50, at most ~0.3 ms; ~2.3 ms for the 8 joins a tick admits against the 8 ms p99 budget. Not measured on the reference machine.
- Merge 1b of U-TFPB65PGNLOFQHSQ asks the voxels first on the new ground, for every column of a search at once; what stays open there is B-LDKEQGRE4V4AH2EB. This item then stands for the old ground only, and goes with it.
