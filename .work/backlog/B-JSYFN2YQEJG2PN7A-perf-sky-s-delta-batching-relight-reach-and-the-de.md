---
created: 2026-12-05
---

# B-JSYFN2YQEJG2PN7A Perf: one edit's relight reach

## Why
Performance work. One edit relights every followed chunk its light reaches: 27 mesh jobs, about 25 ms of worker time on the reference machine. It is in budget, but it grows with the view.

## Notes
- The delta-batching half of this item moved to B-2A7BOWBMRMBGMAOP (2026-12-15 backlog cull): it is a bandwidth question, this one a worker/mesh cost.
- Tried on 2026-12-31 (trial/edit-burst 66fb35251 and 6e96bc7ba, never merged; `new-ground/edit-burst.md` on the shelf): an edit lists only the chunks it reaches. In bursts of eight builders a client then meshes 1,408 to 1,596 chunks where it meshed 7,000 on the new ground, 2,132 to 2,552 of 5,280 on the old, and the own build shows two to three times sooner; every chunk made anew afterwards was as drawn. 94 % of the meshes made today are equal to what was drawn. It needs a digest of the light at each border in each mesh, and a chunk that waits for a neighbour's slot must still be woken by it. Six core tests state today's rule. It changes when a chunk is listed for a mesh, so the lead of the looks hears of it first.
