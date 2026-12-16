---
phase: execute
awaiting: owner
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - The light job publishes each carried light's corner levels and the actor shader reads four values a light; merge and never-darker tests pass
  - Walkers (seven carriers) terrain p99 on the reference machine measured against main, interleaved, with session-block and GPU byte costs
  - Slab-edge spill shot for the owner before any merge
---

# task/corner-grid

## Purpose
Spike the corner grid of carried light: four reads a light, to win back terrain's margin with many carriers

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-FTZBBZF4TODASCPB A corner grid of carried light, four reads a light, for when a judged scene has many carriers

### Why
The shader blend of carried light (D-POPK6KKQKG2YHS3Z) reads nine grid voxels a light where main read four. On the reference machine, seven carriers in view put terrain's p99 at 6.98 and 7.10 ms against its 7 ms budget (main 6.02 and 6.08); one carrier costs nothing measurable. The owner chose to ship the blend over this, so it waits for a judged scene with many carriers.

A corner grid would have the light job publish each light's corner levels, so the shader reads four values a light as main did; terrain is expected back near main's 6.0 ms. Its cost: 28,276 to 30,887 bytes a carried light, +244 KB of session block and +162 KB on the GPU; changes to the light job, the actor shader, and the merge and never-darker tests; and a spill of up to one voxel at slab edges, to be shot for the owner before it merges. The design is in task/night-tune's DESIGN.md, option A (dig U-C6Q227MPER5U6YTO).

### Notes
perf. From task/night-tune's close (U-C6Q227MPER5U6YTO, 171c2dff; slice/night's Evidence). Two interleaved rounds on the reference machine against main 7b8e800d, p99: walkers (seven carriers) terrain 6.02-6.08 to 6.98-7.10 ms against its 7 ms budget, GPU 12.03 to 12.80-12.93 against 14; frame (one carrier) terrain 4.10 to 4.10, GPU 7.30 to 7.23-7.36. The owner chose ship-blend against the lead's recommendation of the corner grid (D-POPK6KKQKG2YHS3Z). pi's check of the sheet: the grid is unmeasured, and by design restores main's margin, about 0.9 ms inside the budget, not headroom (`dev-proc dig U-C6Q227MPER5U6YTO`, review-floor-sheet.md). Take it up when a judged scene has many carriers, or when terrain's budget is next measured over.
- Ruling (2026-12-15, spike it now, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): the owner's comment "spike it now" overrides the wait for a judged many-carrier scene; priority 1, for the lead to promote to a unit. Screenshots of any slab-edge spill still come before a merge.


## Next
Rejected by the owner: the corner grid folds light over a roof edge where no ray from a held light could reach. Next: find whether the fold is the corner grid's own (light carried to vertices the light cannot see) or a main defect it exposes, then propose rework or scrap. Branch task/corner-grid (070b8d67) stays unmerged.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
- 2026-12-16 owner 2026-12-16 (sheet drive-calls/2026-12-16-corner-grid, corner-grid-look = reject): "in After the light bends around the corner in an unnatural way - it's like it's a sheet of paper folded over the corner (downwards) where no ray from a held light would feasibly reach"
