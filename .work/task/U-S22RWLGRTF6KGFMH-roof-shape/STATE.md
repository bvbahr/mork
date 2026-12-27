---
phase: execute
parent: U-TGB6SMWI4JWUHT5V
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - The owner has seen a pitched roof of visible steps and one of slanted blocks, whole and broken, near and far, with a body on it, and has chosen
  - A reviewed design says what the chosen roof is for a step, a shot, a look, light, a placed block, the far mesh and a mod
---

# task/roof-shape

## Purpose
Settle what a pitched roof is made of. The study's houses have slates on a slope, a world of half-metre cubes has steps, and a roof has to be broken, walked on and dug like everything else.

## Scope
In:
- pictures from the real client of both: steps that one sees, and slanted blocks. Each whole, with a hole at the eave, the ridge and the gable's edge, from above and below, near and far, with a body standing on it
- the design of the one the owner picks

Out:
- slates laid flat over hidden steps: feet and the block one digs would lie up to half a metre under what one sees
- slanted ground: that is the facets' (slice/faceted-ground)

## Context & constraints
- The owner: "we shall not do stop gap measures". So what a slanted block costs to build is no reason against it by itself.
- A body is an upright box, so on a slope of 45° it touches with its uphill edge and stands some 0.3 m clear in the middle. On the new ground's slopes it is the same, so it is one question for both: how feet are drawn on a slope.
- What a slanted block would reach, by the last review: the step on facets, whose blocks are whole boxes, and the far zombies' cheaper one; the ray that aims and shoots, and the mark on the aimed block; sight and light, which know only open and shut; placing one with its direction, by a player or a mod; its underside and cut sides; the far mesh, where a gable's wall fills the hole of a broken roof block; and eight of the 64 kinds of block a chunk can tell apart.
- The owner, 2026-12-26 (sheet new-looks, drive-calls/2026-12-26-new-looks on the shelf), chose neither steps nor slants and asked: "why can't we keep the study's?" So the study's roof is an option again. It was left out because slates over hidden steps put feet, and the block one digs, up to half a metre under what is seen. To be put to them: slanted blocks as the solid shape, with the study's slates and eaves as models on top that fall with the block under them.

## Next
Criterion 1 is met: the owner chose slanted blocks with the study's slates on 2026-12-27 (D-PYB3BRO67XFTAJRG). Now the design (criterion 2), then its review. It starts from `gpc21:/opt/coding/share/mork/roof-shape/review.md` and the trial's rules (`client/look/dress.mjs` on `trial/study-house`), and says besides what a slate and a solid post are for the step, the ray and sight. Beside it, one roof block is broken live on `trial/study-house`, which nobody has done yet. Until the slanted blocks are built, playable buildings have roofs in steps.

## Evidence
- The trial, `trial/roof-shape` at `4ae5c3a63`: twelve pictures with the study's roof, the steps and the slants side by side, near, far, at night, with three holes, and with a body on them; `gpc21:/opt/coding/share/mork/roof-shape/report.md`. The slants take fewer triangles than the steps (4,360 to 4,636 near by).
- Its review, `gpc21:/opt/coding/share/mork/roof-shape/review.md`: slants win near by, at 30 m and with holes; steps win with somebody on them. From afar a slanted roof falls back to steps wherever its height or depth lies half a metre off the grid of whole metres, so a roof has to stand on even heights, or the far mesh needs another rule.
- The study's slates and trim on breakable houses, `trial/study-house` at `1d1034e42` (never to be merged), its pictures and the sheet's review in `gpc21:/opt/coding/share/mork/study-house/`. On the reference machine, two runs agreeing, GPU time: slates add 0.34 ms to the models' part near by and nothing to the whole frame; a fully dressed house adds nothing measurable alone and 0.75 ms near by in the study's yard. A street is not measured. Not there yet: the sagging ridge and the boarded gap, solid posts and doors, a roof block broken live, and a far house without steps sticking out past the gable.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
