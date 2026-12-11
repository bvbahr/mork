---
created: 2026-12-11
---

# B-5BSNA24YH4RO4SWN terrain-pages copies next_live whole on every upload

## Why
task/sector-cull hands the client the sector table and next_live in place of the flat live list, and terrain_upload copies next_live whole each upload: terrain-pages read p99 336 µs on the build host (software, unjudged) where slice/terrain-cull's DESIGN expected under 160.

## Notes
Judge it in task/cull-judged's deb19 runs first; copy only the changed links if it holds.
