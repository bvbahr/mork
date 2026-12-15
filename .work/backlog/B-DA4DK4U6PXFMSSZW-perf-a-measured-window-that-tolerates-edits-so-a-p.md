---
created: 2026-12-11
---

# B-DA4DK4U6PXFMSSZW perf: a measured window that tolerates edits, so a part with builders reads its frames in the world

## Why
A measured window's warm-up starts over whenever the view is not whole (client/src/measure.c), and each edit leaves a chunk to be meshed again, so builders in view keep it from opening. The avatar parts therefore read the whole visit, whose frames are mostly the join and the load, and the tail of eight players standing in view is not known.

## Notes
perf. From task/avatar-measure (U-PCDQYMJ3HGXCWKRQ). The window's wholeness test is client/src/measure.c#view_whole, used by measure_frame_end; the parts are the frame-players runs (tools/harness/src/run/frame_run.rs). A window that tolerates edits (the view whole but for the chunks an edit touched) would let frame-players and frame-eyes read their frames in the world; their p99s would then judge the standing frames, and the scenarios store's baselines for them would move. Longer visits (more ticks) may be a cheaper stopgap, as the visit ends at the later of its ticks and playable (client/src/visit.c), so ticks past the join lengthen the time in the world.
