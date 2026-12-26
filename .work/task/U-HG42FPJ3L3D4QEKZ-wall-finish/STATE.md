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
A PLAN.md, by a planner at a free slot, then the build. The cracks it waited for are on main (dbffe653e): chunks with a damaged block are drawn by a pipeline of their own (D-ZS43UVPNS5JBWJAV), so the finish goes into both and a wall must not change its look when one of its blocks is hit. The light's trial (task/air-and-sun) starts from a build that has both, and there the budget is judged.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 2026-12-25, the owner on the sheet `building-blocks`: farmhouse, garage, placed, brick and inside all `yes`, no comment.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
