---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - The light job packs each carried light's levels, 4 bits each in blocks of 2x2x2 voxels, and the shader reads four words a light where it reads nine; the shown levels are the ones shown today, exactly, held by a test over generated scenes on both the core's and the shader's side
  - The merge and never-darker tests pass, and shots of the roof edge by night differ in no pixel from before
  - Walkers (seven carriers) and the eight players' scene, runs taken in turn with main on the reference machine under a rule fixed first, show what terrain's p99 gains; the bytes a light, of the session block and on the GPU, are stated
---

# task/corner-grid

## Purpose
Draw carried light with four reads a light and exactly today's look, to win back terrain's margin with many carriers

## Scope
In: the levels' packing in the light job, the terrain's and the actors' shaders, their agreement tests, the measurement.
Out: any change of the look; the corner grid at 070b8d67, which the owner turned down and which is not built on.

## Context & constraints
- The look is ruled: the same levels, no brighter or wider fold (the owner, 2026-12-22).
- A probe checked 646,866 patches of this packing, all exact, in about 17,390 bytes a light: packing-probe.patch in drive-calls/2026-12-22-light-round-corners of the shelf, against core/src/world/mesh/tests.rs.

### Origin
Promoted from backlog: B-FTZBBZF4TODASCPB A corner grid of carried light, four reads a light, for when a judged scene has many carriers

### Why
The shader blend of carried light (D-POPK6KKQKG2YHS3Z) reads nine grid voxels a light where main read four. On the reference machine, seven carriers in view put terrain's p99 at 6.98 and 7.10 ms against its 7 ms budget (main 6.02 and 6.08); one carrier costs nothing measurable. The owner chose to ship the blend over this, so it waits for a judged scene with many carriers.

A corner grid would have the light job publish each light's corner levels, so the shader reads four values a light as main did; terrain is expected back near main's 6.0 ms. Its cost: 28,276 to 30,887 bytes a carried light, +244 KB of session block and +162 KB on the GPU; changes to the light job, the actor shader, and the merge and never-darker tests; and a spill of up to one voxel at slab edges, to be shot for the owner before it merges. The design is in task/night-tune's DESIGN.md, option A (dig U-C6Q227MPER5U6YTO).

### Notes
perf. From task/night-tune's close (U-C6Q227MPER5U6YTO, 171c2dff; slice/night's Evidence). Two interleaved rounds on the reference machine against main 7b8e800d, p99: walkers (seven carriers) terrain 6.02-6.08 to 6.98-7.10 ms against its 7 ms budget, GPU 12.03 to 12.80-12.93 against 14; frame (one carrier) terrain 4.10 to 4.10, GPU 7.30 to 7.23-7.36. The owner chose ship-blend against the lead's recommendation of the corner grid (D-POPK6KKQKG2YHS3Z). pi's check of the sheet: the grid is unmeasured, and by design restores main's margin, about 0.9 ms inside the budget, not headroom (`dev-proc dig U-C6Q227MPER5U6YTO`, review-floor-sheet.md). Take it up when a judged scene has many carriers, or when terrain's budget is next measured over.
- Ruling (2026-12-15, spike it now, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): the owner's comment "spike it now" overrides the wait for a judged many-carrier scene; priority 1, for the lead to promote to a unit. Screenshots of any slab-edge spill still come before a merge.


## Next
An Opus coder builds PLAN.md on task/corner-grid-packed, off task/lit-draw's head 94c0d4a5 (lit-draw merges first; its squash is then recorded as merged). The speed is measured right after the switch commit, by PLAN.md's rule. Terrain's fine faces read four words a light; actors read at any parity and keep eight, so criterion 1's four is terrain's (the owner is told).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The fold (2026-12-22, main 1b228539 against 070b8d67, a level 8 glowstick over the building's wall, no straight ray to any point on it): both have one. One voxel in from the rim main gives 2.99, 2.5, 2, 1, 0 at 0, 0.5, 1, 2 and 3 voxels below the edge, the grid 3.98, 3.0, then the same. The grid adds 14 to 22 % of the light on the wall, and a green light shows over moonlight only above about 3.3, so the owner saw the grid's and not main's. In 47 generated scenes 34 % of the faces main lights had no straight ray from the light at five points tested.
- The need: walkers' terrain p99 on the reference machine was 6.21 to 6.85 ms on main and 4.80 to 4.99 with the grid (2026-12-15 and 16), against 7; frame-players 5.38 on 2026-12-22. No walkers run since the slopes. Another form, levels packed 4 bits each in 2x2x2 blocks, gives main's nine levels from 4 reads (646,866 patches checked, all exact) in about 17,390 bytes a light against 28,276; its speed is not measured.
- The owner (sheet light-round-corners, 2026-12-22): light-round-corners = accept, faster-light = build, so the packed form is built now, against the recommendation to park it.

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
