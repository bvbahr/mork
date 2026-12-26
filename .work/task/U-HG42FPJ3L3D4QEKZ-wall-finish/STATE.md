---
phase: initialize
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - 'A block whose content states a finish is drawn with it in the shipped client, near and far, whether the generator laid it or a player placed it, and a block that states none is drawn as before'
  - 'Terrain and sky stay within 7 ms p99 and the whole frame within 14 on the reference machine, at the measured view, with the cracks and the new light in the same build, by a run that checks that the walls were drawn'
  - 'The tests that DESIGN.md, section 5 says the real build owes are in the suite, and breaking or placing a block changes only what section 3 allows'
  - 'The farmhouse in the shipped client is still the one the owner said yes to, by their word'
---

# task/wall-finish

## Purpose
Walls of breakable blocks get the look the owner chose for buildings: panels of slightly different colour with slanting borders and soiled feet. The study only had it on models that nothing can break.

## Scope
In:
- the finish as content of a block, worked out by the mesh job and unpacked by the shader (DESIGN.md, way B)
- the new block that a soiled foot needs, and the finish of the blocks buildings are made of today
- what the cracks' code needs changed so that cracks lie on the true block (section 3)

Out:
- roofs, doors, windows and other trim, and how a building is laid out
- chipped corners, long folds and papered rooms: the owner took the walls without them
- the light, which is task/air-and-sun's

## Context & constraints
- The design was made and tried in task/look-study. The owner said yes to all five questions on 2026-12-25 (DESIGN.md, section 6).
- The trial is `trial/look-building-blocks` (a98f237e5, on the remotes, never merged). It stands on the study's branch, so it is a pattern to build from and nothing to merge. Two of its rules are known to be wrong: section 2, "It stays put", and the tests in section 5.
- The cracks touch the same shader and the same words of a face, and their code is another lead's: the bits they may use are agreed (`v_block` 11–15 and 18–23, the upper 12 of a run's entry). They come to main first.
- The finish cost 0.02 to 0.04 ms of terrain in the trial, by a run that judges nothing.

## Next
`PLAN.md` is ready; build begins once `task/playable-ground` (and `task/walls-that-hold`) land, or Commits 1–3 can start immediately against `2787fb839`'s 4-word `Quad` layout (leaving `w3[0..30]` and `v_block[22..24]` free for pitched roofs). Two taste/scope questions wait on the owner before Commit 4 (base palette + `plaster` in `base`; whether saved-world farmhouse walls without roof/trim models satisfy criterion 4 now). Commit 4 is the first commit that shows the owner something.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 2026-12-25, the owner on the sheet `building-blocks`: farmhouse, garage, placed, brick and inside all `yes`, no comment.

## Harvest
- [ ] perf: wall-finish costs and headroom (worked out: +7–14% mesh job on wall-heavy chunks, ~0% on unfinished chunks via fast-path skip; guessed <=0.1 ms GPU leaving ~0.3 ms of terrain+sky's 7 ms in crowd-d256-night-near-lit and 2.3–3.2 ms in wall/crack scenes; disproved if mesh_job::bench ratio >1.25 or terrain+sky >7 ms / frame >14 ms p99 on reference machine)
- [ ] decision: Quad finish bit layout (6-bit block id in w0[12..17], tone w0[18..20], dirt w0[21..22], contiguous 24-bit slides in w1[3..26], SLID_BIT at w1[27], preserving w3[0..30] and v_block[22..24] for pitched roofs)
- [ ] decision: amend D-BBQJOQ6UQIO44Q34 for finished blocks (painted borders slide up to 7 cm while collision, aim, and cracks keep the true cube)
- [ ] learning: clamping slid crack_point to chunk-local [1/1024, 16-1/1024] in VS prevents local-cell 0 and 15 crack-grid wrap without passing chunk coordinates to FS
