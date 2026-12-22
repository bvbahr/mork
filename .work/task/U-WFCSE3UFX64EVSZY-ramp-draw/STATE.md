---
phase: execute
parent: U-QK36SQWLGL4C4XC2
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - 'The encoding contract in DESIGN.md is judged ready by the reviewer before any product code: the quad''s and the page header''s bits with the ladder''s and navigation''s, corner heights and the diagonal, trimmed sides, a corner''s normal, corner shade on a slope, how a material is picked, the worst case of quads, pages and scratch, and the bounds the culler reads'
  - 'Fixtures with ramps draw the model''s own corners: the shader''s copy is held to the core by the Agreements tests, fine boundaries are crack-free across chunk edges and corners, and a ramp in a chunk''s top layer is not culled at a frustum or sector edge'
  - Where a fine sloped mesh meets a coarse stepped one no hole shows, after an edit and across a level transition, tested on the adjoining meshes
  - A neighbour the mesh job does not hold is unknown ground and never air, tested with a marked edge beside an absent neighbour, and the longest run a mesh holds is confirmed or changed with SIDE_TRIM
  - 'Shipped content draws as before: the frame scenarios on the reference machine hold gpu-terrain at most 7 ms p99 and gpu at most 14 ms p99 with no measurable rise against main, and a ramp-bearing fixture''s cost is recorded beside them'
---

# task/ramp-draw

## Purpose
The terrain draws the slopes the model derives, in its one paged draw, proven with fixtures while the slice's gate stays closed (PLAN step 3).

## Scope
In:
- the quad's layout, the fine mesher's tops, risers and hidden sides, the mesh job's own view of the ground
- the model's answer by corner, for ground that is not all held
- the terrain's vertex and fragment stages, the page header's facings, the never-darker check's slope pixel
- the tests that hold the copies, and one measured run on sloped ground

Out:
- coarse meshes, which keep plain steps
- smoothed normals, materials and textures: the look's, for which DESIGN.md only keeps the place
- walking, aiming and sight on slopes (PLAN steps 4 and 5), and opening the gate (step 6)
- stair pieces (B-M2JZ2DIJE4SPQOWB), for which seven bits are reserved

## Context & constraints
- Terrain stays one paged draw (D-ZS43UVPNS5JBWJAV), and its cost follows the quad slots drawn (L-GD2FKL5WRNUN7H5R)
- Step 2 (U-YF3JPOCRDJZAJSW5) brings the slots' block and mode words and the cap in `Welcome`; the mesher's part waits for it
- task/ladder-rails is on main; the new layout moves its four bits of the old first word
- Shipped content has no ramp length, and the gate refuses one, so only fixtures draw a slope; the measured run on sloped ground comes from a branch that never merges

## Next
- Commits 1 and 3 to 6 of DESIGN.md's order are on main, and the mesh job's loop is mended (4ad66e97). What is left is the last criterion: the eyes scene's terrain costs more with the slopes' code than without (Evidence, the paired runs), so "no measurable rise" is not met, though both budgets are.
  - the nine runs in turn did not part the shader from its parent by their rule (Evidence), but all runs together point at the slope's branches in the fragment stage. Next is a cheaper form of that stage, for when a slot is free (L-2G656AQKKVCIR4PQ, L-Q3SNOLQFDSZW5XB5), judged in frame-eyes by a rule fixed before it
  - if none is found, the owner's word on the rise
- The contract stands. The reviewer's verification closed four of seven findings and left three open, which the lead narrowed instead of a new round, as none is a fault slopes add: flat ground already shows the same gap from inside an opaque cube that can be entered, and under a chunk that arrives, and the light check's margin is a test's to cover. DESIGN.md says each. The code reviews judge the commits against it.

## Evidence
- 2026-12-22 the count in DESIGN.md: a throwaway test over three generated places at both views, never committed. Runs of 5 against today: quads -2.8 to -3.9 %, listed runs -0.7 to +2.2 %. Counted again after the review, with each slope drawn by the chunk that holds it. Counts only; nothing was timed
- Commit 1, the quad's new layout: an ordinary quad's decoded vertices keep the digest taken before the layout moved. On the reference machine at the measured view, commit 27740562bf against main's 6ea2727f79: GPU frame p99 6.66 to 6.72 ms on both (14 allowed), terrain p99 4.35 to 4.41 against 4.29 to 4.35 ms (7 allowed).
- Commits 3 and 4, the interior's light and the sloped forms: astra's code review said MERGE after one fix round. At 9b37d007 terrain cost 5 % more on the reference machine with no slope drawn (mean 3795 us against 3604 and 3620), so they were held back. b8aa2095: 3600 and 3585 us in two runs, against a bound of 3656 set before the work, p99 4352..4415 (7000 allowed). astra's review of that fix: MERGE, with one low for the tests, fixed with commit 5
- Commit 5, the mesh job's own view of the ground: astra's code review said MERGE, with two lows in its tests, both fixed; the named suite passed 3 of 3
- Commit 6, the mesher's tops, risers and hidden sides: astra's code review said MERGE, with two lows in its tests, both fixed and seen to fail. The crack, seam, coarse-neighbour and two-ages tests judge the quads as the shader's copy decodes them. A generated place gives the 95,129 quads it gave before, digest and all, by the coder's count. Unmeasured, on the build host: the mesh job of shipped ground is within the host's noise of main's (527 to 577 µs at p50 against 541 to 561), and with every solid voxel marked at a cap of 5 it takes 1.6 to 1.75 times the flat one's. DESIGN.md's remedy, one window shared between cells, is not built: no shipped content bears a ramp, and the work is a worker's and never the frame's. It is judged again when content does
- The reference machine's whole scenarios run at 1aaa71cb (20261222T052036Z-scenarios), with no ramp in play, against a0f60f12 before slopes could be drawn (20261222T011932Z): every client budget holds, terrain p99 4.42 to 5.44 ms against 4.42 to 5.63 (7 allowed), GPU frame 5.95 to 8.45 ms (14 allowed), and the ten breaches are the same known ones of the server's tick. Two figures rose and are being explained: mesh jobs' p99 by 9 to 12 % in all three frame scenarios, and the frames until the view is whole after a walk, 25 against 2 to 14 before, from one run
- The rise in the frames until the walk's chunks are drawn is real: `viewer.walk.frames_behind` was 23 on a second run, at 48ed3df9, after 25 at 1aaa71cb, against 7 and 10 at a0f60f12.
- Both rises, on the build host: every commit makes the same 14,157 jobs for a join and 23,415 with the walk, none twice, so the jobs themselves are slower. Over ten paired runs commit 5 is 17 % slower on the mean, always between 13 and 22; with the lay loop it replaced put back it is as before (374 us against 368, and 460 without). `mesh_job::bench` never showed it, as it lays its chunks with a loop of its own. That the slower jobs also explain the late chunks is likely and not proven
- Pinholes at the level borders, sloped against square, in day views 52 and 100 m round and along a ridge: none and none, none and none, 13 and 14, and none in a sloped picture that the square one lacks. Two views at 100 m have clear pixels at the skyline that look like far ground not yet arrived; they are taken again
- The culler's row holds: with either side of it changed alone, one of its two tests fails
- 2026-12-22 the mended loop (4ad66e97): the jobs' p99 is within 5 % of a0f60f12's in two of the three frame scenarios (players +2.7 and +4.1 %, unsynced +2.2 and +12.1, eyes +5.6 and +2.8), and `frames_behind` is 6 and 5, where 14 was the most allowed and the slow loop had 20: both parts of the rule are met, though the means stay 3 to 11 % higher. On sloped ground `mesh_job::bench` takes 1448 us in the mean against 783, p99 3344 against 1098, with 4.6 % fewer quads. The pinhole views held for 30 s show none that only slopes have
- 2026-12-22 paired runs in turn on the reference machine, d3f2ead5 (before slopes could be drawn) against 4ad66e97, by a rule fixed before them: a rise counts if every run after is worse than every run before. GPU p99 in us, terrain then whole frame:

  | Scene | Before | After |
  |---|---|---|
  | frame-eyes, terrain | 5055, 5055, 5027 | 5119, 5631, 5631 |
  | frame-eyes, whole | 7935, 7871, 7871 | 7935, 8447, 8447 |
  | frame-players, terrain | 5695, 5695, 5887 | 5439, 5375, 5439 |
  | frame-players, whole | 8703, 8831, 8959 | 8447, 8447, 8447 |

  So terrain's rise in the eyes scene counts, the whole frame's there does not (one tie), and players in view cost less. Both budgets hold. One run of the seven of eyes was left out, as it exited 1 without the mark `connect-to-near-meshed`; it is not known why
- 2026-12-22 25bb9de1, the shader's sloped forms with nothing making one, against its parent in frame-eyes, by a rule on terrain's mean: 4067, 3800 and 4119 us with it, 3694, 3624 and 3841 without. **The rule failed**, as 3800 is under 3841. The p99 does part them (6015, 5951, 5695 against 5055 three times), but was not the measure named, so it is only what the next runs' rule was made from
- 2026-12-22 nine runs of frame-eyes in turn, terrain's p99 in us, by a rule fixed before them (the shader costs if every run with it is above every run without):

  | Build | Runs |
  |---|---|
  | without the slopes' shader (25bb9de1's parent) | 5055, 5119, 5759 |
  | with it (25bb9de1) | 5631, 5695, 6015 |
  | with it, the slope's branches out of the fragment stage | 5119, 5055, and one that does not count, as it exited 1 without `connect-to-near-meshed` |

  **The rule failed**: 5759 without is above 5631 with, so the cost is not shown by it. Seen afterwards, and so no verdict: over the three sets of runs 8 of 9 with slopes in the build have a p99 above 5.5 ms, and 1 of 9 without

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a slope's four corner rises are packed in the terrain's three-word quad, which drops its size and wide corner to hold them; a buffer a chunk and a finer split lost (DESIGN.md)
- [ ] decision: a slope's lifted edge is closed by a riser quad of its own, drawn at every chunk side whatever the neighbour is meshed as, and no side face is stretched, so meshes of one snapshot have no T-junction
- [ ] decision: a slope is drawn by the chunk that holds the air voxel it lies in, not by its ground's, so every chunk draws only inside its own volume: no mesh needs a neighbour's level, and no box or bound grows
- [ ] decision: an interior of a slope is lit from the point itself in the voxel it lies in, a face on the lattice from the voxel in front; the vertex stage tells them apart in the triangle's flat bits
- [ ] decision: ground that is not held keeps down the corners that need it, for every cell at the corner, where movement answers `Unknown`
- [ ] decision: the server's longest run bounds the runs content names as well as the marks, where a client derives a slope, so what it draws cannot reach past what a job holds
- [ ] learning: easing one-block rises costs the terrain no quads, as the sides the slopes hide outnumber the risers they add (-3 to -4 % on generated ground)
- [ ] learning: a sloped top can be seen from under its chunk's floor, so a run's facing mask needs the sides it tilts toward, not +y alone
- [ ] learning: a quad whose form is a slope's top counts as sloped even with all four rises at 0, so "does this chunk hold a slope" has to be asked of the rises
- [ ] learning: a call per face in the mesher's inner loop showed as about 3 % of the whole mesh job, though it did nothing where no slope was
- [ ] backlog: one derivation window shared between a chunk's cells, if meshing marked ground shows in play once content bears ramps: 1.6 to 1.75 times a flat job at a run of 5
- [ ] backlog: smoothed corner normals as the quad's fourth word, when the look asks for them; the one cell `NORMAL_RING` keeps is for this
- [ ] backlog: content refuses a cube that is opaque and can be entered, as every face of the ground beside it is left out and an eye inside it looks through the world
- [ ] backlog: B-M2JZ2DIJE4SPQOWB's draft names the old bit places; its seven bits are now the field's 6 to 12, and a cell beside a stair must stay square
- [ ] backlog: which of a block's turf and earth a slope's top shows by its steepness is in DESIGN.md but in no commit of its order; it belongs with the look's materials
- [ ] backlog: `beam` in the light check asks the sim 1/256 of a voxel out for a triangle on the lattice, and from the point itself inside a slope; the Agreements row names neither
- [ ] process: `scripts/content.sh` run in a worktree without `mise x --` writes into the main checkout's build folder, as nothing else tells it the worktree's own
- [ ] backlog: a frame-eyes run ended without `connect-to-near-meshed` though the join ended (`client/src/visit.c` reports it only if a pump sees every near chunk meshed at once): find out why, as it costs a run
- [ ] learning: two runs of a frame scenario cannot show a 5 % rise in a p99; builds run in turn, three each, under a rule fixed first, could
