---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - The light job publishes each carried light's corner levels, the terrain shader reads four values a light and the actor shader eight; merge and never-darker tests pass
  - Walkers (seven carriers) terrain p99 on the reference machine measured against main, interleaved, with session-block and GPU byte costs
  - Slab-edge spill shot for the owner before any merge
---

# task/corner-grid

## Purpose
Spike the corner grid of carried light: four reads a light, to win back terrain's margin with many carriers

## Scope
In: the light job publishes a 30^3 lattice of voxel corners a carried light (each point the brightest of the eight voxels around it) in place of the 29^3 voxels; the terrain fine branch blends four lattice points, the actor shader eight; the merge, the oracle and the tests follow.
Out: any change to the pooled copies' reach, the coarse branch's blend, or the sim's light.

## Context & constraints
Carried light's exact voxel levels stay the sim's (`carried_voxels`); the published bytes are a view of them, so the check oracle and the tests judge against the voxels. A face is never darker than the voxel in front of it (a lattice point is at least that voxel).

### Origin
Promoted from backlog: B-FTZBBZF4TODASCPB A corner grid of carried light, four reads a light, for when a judged scene has many carriers

### Why
The shader blend of carried light (D-POPK6KKQKG2YHS3Z) reads nine grid voxels a light where main read four. On the reference machine, seven carriers in view put terrain's p99 at 6.98 and 7.10 ms against its 7 ms budget (main 6.02 and 6.08); one carrier costs nothing measurable. The owner chose to ship the blend over this, so it waits for a judged scene with many carriers.

A corner grid would have the light job publish each light's corner levels, so the shader reads four values a light as main did; terrain is expected back near main's 6.0 ms. Its cost: 28,276 to 30,887 payload bytes a carried light (30,888 padded to whole shader words), +244 KB of session block and +162 KB on the GPU; changes to the light job, the actor shader, and the merge and never-darker tests; and a spill of up to one voxel at slab edges, to be shot for the owner before it merges. The design is in task/night-tune's DESIGN.md, option A (dig U-C6Q227MPER5U6YTO).

### Notes
perf. From task/night-tune's close (U-C6Q227MPER5U6YTO, 171c2dff; slice/night's Evidence). Two interleaved rounds on the reference machine against main 7b8e800d, p99: walkers (seven carriers) terrain 6.02-6.08 to 6.98-7.10 ms against its 7 ms budget, GPU 12.03 to 12.80-12.93 against 14; frame (one carrier) terrain 4.10 to 4.10, GPU 7.30 to 7.23-7.36. The owner chose ship-blend against the lead's recommendation of the corner grid (D-POPK6KKQKG2YHS3Z). pi's check of the sheet: the grid is unmeasured, and by design restores main's margin, about 0.9 ms inside the budget, not headroom (`dev-proc dig U-C6Q227MPER5U6YTO`, review-floor-sheet.md). Take it up when a judged scene has many carriers, or when terrain's budget is next measured over.
- Ruling (2026-12-15, spike it now, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): the owner's comment "spike it now" overrides the wait for a judged many-carrier scene; priority 1, for the lead to promote to a unit. Screenshots of any slab-edge spill still come before a merge.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The owner judges the spill shots; then merge the branch (the grid pays) or drop it.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: lattice published, terrain reads four points, actor eight (an unchanged read count: an actor sits inside a voxel and blends its eight corners, so it is brighter only; the measured actor GPU time also fell, see criterion 2). `mise run check`, `analysis` and `test` (1338 passed) pass on the branch.
- Criterion 2, reference machine, interleaved main (f16b54f7, the code of main), grid (9c579aa435), main, grid; p99 in ms, GPU timer:
  - walkers terrain: main 6.78-6.85 and 6.21-6.27, grid 4.93-4.99 and 4.80-4.86
  - walkers GPU: main 12.42-12.54 and 12.16-12.23, grid 10.50-10.62 and 10.62-10.75 (budget 14)
  - walkers actors: main 4.67-4.74 and 3.78-3.81, grid 3.52-3.55 twice
  - frame (one carrier) terrain 4.10-4.16 on both, GPU 6.40-6.46 on both
  - The grid is faster than main on seven carriers, not merely back to it; the cause is not isolated.
- CI (ci.yml on task/corner-grid, run 49668991868): success, 14 min.
- Criterion 3: the same night views on main and the grid (glow side and corner, glow-cave above and behind, frame-beam-night side and corner), 12 images, <main|grid> pairs, at http://10.11.1.21:8765/_/s/jt7s6bupvd (kept in the scratch folder U-5YQGOHTYV46Z36BK). To the lead's eye the pairs are near identical; the grid's glow is a little smoother. Four more pairs (roof-edge rim, close, along, top) frame the glowstick on the edge of a building's roof, the roof slab's top over open air at midnight, a lit rim with the drop behind it: no spill past the edge shows, the lit rim squares look the same on both. Not merged; the owner judges.
- Bytes: a carried light 28,276 to 30,887 payload bytes (27,000 + 3,375 + 512), 30,888 as stored, padded with a zero byte to whole shader words. Session block +244,032 B (31 slots x 3 buffers x +2,624 after 64-byte alignment); GPU +161,944 B (31 x 2 x +2,612).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: corner grid, walkers p99 terrain main 6.2-6.9 ms to 4.8-5.0 ms, GPU 12.2-12.5 to 10.5-10.8 ms, frame unchanged; +244 KB session block, +162 KB GPU

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
- 2026-12-16 lattice built; check, analysis, test and CI green; walkers measured against main; spill shots handed to the owner
