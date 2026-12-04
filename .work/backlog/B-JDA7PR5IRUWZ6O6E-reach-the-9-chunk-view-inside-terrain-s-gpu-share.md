---
created: 2026-12-04
---

# B-JDA7PR5IRUWZ6O6E Reach the 9-chunk view inside terrain's GPU share

## Why
TODO: the need or problem, and who has it.

## Notes
perf. On rob1 the 9-chunk view (fog 48-72 m) draws terrain at 9.47 ms p99 against 7 ms, so the shipped view is 6 chunks until slice 7. Levers: indexed or instanced quads (4 vertex runs a quad, not 6), draws sized to real quads (pages are 90% full, so about 10%), occlusion culling, coarse far meshes. The 128 m view of D-CBCY4M2MH23FPM7A needs all of slice 7.
