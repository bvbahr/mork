---
phase: execute
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - A block whose content states a finish is drawn with it in the shipped client, near and far, whether the generator laid it or a player placed it, and a block that states none is drawn as before
  - Terrain and sky stay within 7 ms p99 and the whole frame within 14 on the reference machine, at the measured view, with the cracks and the new light in the same build, by a run that checks that the walls were drawn
  - The tests that DESIGN.md, section 5 says the real build owes are in the suite, and breaking or placing a block changes only what section 3 allows
  - The farmhouse in the shipped client is still the one the owner said yes to, by their word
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
- The owner, 2026-12-26 (sheet new-looks, drive-calls/2026-12-26-new-looks on the shelf): yes, the walls still have the look they approved, and the known flaws can wait. Criterion 4 holds for the walls; what they miss on the buildings is the study's other parts (task/building-plans).
- The owner, 2026-12-27 (D-PYB3BRO67XFTAJRG): houses get the study's colours and materials now, before the light. So the finish of the building blocks changes to the study's numbers (`client/look/house.mjs` on `trial/study-house`), and criterion 4 is judged again on that house.

## Next
Commits 1 to 4 of `PLAN.md` are built, on `task/building-plans`, where all further work on the finish happens.

1. The owner judges the finish on the generator's houses (criterion 4), on the same walk as for `task/building-plans`.
2. Commit 5: the gate that says the walls were drawn, and the reference machine's runs over a dense settlement.
3. Room in terrain's 7 ms before `task/air-and-sun` adds its light: with the finish the lit night crowd stands at 6.91. Criterion 2 closes only with both in one build.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Reference machine at `00c587133`, 2026-12-26 (`gpc21:/opt/coding/share/mork/wall-finish/rob1-frames.md`), terrain's p99 against 7 ms: lit night crowd 6.91, bare wall 3.52, cracked wall 4.00, scattered cracks 4.45; the whole frame at most 11.26 of 14. The finish costs 0.1 to 0.4 ms of terrain.
- Same commit (`rob1-world.md`): an edit is drawn after 2 frames of at most 4, a join takes 2.81 s of 5, though a wall-heavy mesh job takes 35 to 37 % longer at the median; a warning, since both limits hold.
- Broken in play at `954f6280a`: a plastered wall cracks and breaks, and the faces beside the hole keep tone, dirt and borders.
- 2026-12-25, the owner on the sheet `building-blocks`: farmhouse, garage, placed, brick and inside all `yes`, no comment.

## Harvest
- [ ] perf: wall-finish costs and headroom (measured early: Commit 1 GPU shader cost in `crowd-d256-night-near-lit` leaving ~0.41–0.48 ms of terrain's 7 ms and in today's cracked-wall scenes; Commit 3 interleaved A/B mesh-job cost on both slope and faceted wall-heavy chunks with nonzero finished/slid proof, bounded by `world.edit_drawn <= 4` frames and `join <= 5 s` with +25% as warning only; final criterion 2 requires `task/air-and-sun` in the same build)
- [ ] decision: Quad finish bit layout (6-bit block id in w0[12..17], tone w0[18..20], dirt w0[21..22], contiguous 24-bit slides in w1[3..26], SLID_BIT at w1[27]; cut built facets carry tone/dirt in spare w2[25..29] while natural facets keep zero; preserves w3[0..30] and v_block[22..24] for pitched roofs)
- [ ] decision: amend D-BBQJOQ6UQIO44Q34 for finished blocks (painted borders slide up to 7 cm while collision, aim, and cracks keep the true cube)
- [ ] learning: clamping slid crack_point to chunk-local [1/1024, 16-1/1024] in VS prevents local-cell 0 and 15 crack-grid wrap without passing chunk coordinates to FS
