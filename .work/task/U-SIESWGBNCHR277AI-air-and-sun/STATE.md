---
phase: initialize
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - The shipped client draws the sun from the day cycle, shade by facing, a sky, haze in the sky's colour and the tone curve, by day, dusk and night, and the owner has judged it in play
  - The picture is never darker than the sim's light where the never-darker check looks, and the owner finds zombies in a played night at the distances where they matter
  - On the reference machine at the measured view terrain with the sky stays within 7 ms GPU p99, UI and post within 1 ms and the whole frame within 14 ms with the horde's crowd in view, and the shipped view's figures are reported beside it
  - The warm, halfway and cold states of the look's ambience are content, and a mod adds a state without a code change
---

# task/air-and-sun

## Purpose
Give the shipped game the look's light: a sun that follows the day, shade by facing, a sky with clouds and stars, haze in the sky's colour and a tone curve, by day, dusk and night. It is the first part of the chosen look, waits for neither the new ground nor the models, and everything after it is judged in it.

## Scope
In:
- the sun's and the moon's direction from the day cycle, shade by facing on terrain and actors
- a sky with a gradient, clouds and stars, and haze in the sky's colour in place of today's fog
- the tone curve, inside the draw that scales the world to the window
- the ambience's states as content, and one of them shown at a time
- timers for the sky and for what comes after the world

Out:
- what drives the ambience in play, and how it moves between states: a call of its own for the owner, once the states can be seen in play
- surfaces, sun shadow, grass, bloom and the models, which come after in task/look-study's order
- the new ground, which stays off main until bashing's first version (owner, 2026-12-23)
- any change of what a zombie sees: the sim's light stays as it is

## Context & constraints
- The look is chosen (D-CY5FH4CY3BX7P2ZV): faceted shapes, with warm, halfway and cold as states of one ambience. How each part was drawn and what it cost is in task/look-study's DESIGN.md (U-KZHVP37SBDUUYH37); its code is on `origin/task/look-ground`, a trial that is never merged.
- The study's light took 1.3 ms of terrain's time and 3.4 ms outside it, at the median. With 1.3 ms of the latter being bloom, which is not in this unit. Some of the rest is waste named there: tone in a pass of its own, day and night both worked out for every pixel, stars at noon.
- Terrain holds 6.72 of its 7 ms at the shipped view already, and mork-lead-1's cracks draw with the same shader. What they add is measured before this unit's figures are judged.
- Never-darker (D-DN5S2O3ILYK6OQWP), what fog may do (D-UHPLHWSKSBGO7K5L), the night's curve (D-POPK6KKQKG2YHS3Z) and its floor (D-XYRAJCMSOPZD7246) stand. A part of the look that cannot keep one of them goes to the owner and is not built round it.

## Next
DESIGN.md is the design of a trial that is not merged. First the timers, which wait on nothing since the cracks' drawing is on main (dbffe653e), then the trial. What it waited for, the horde's shadows by the limb, is on main since 2a5f722e8 (2026-12-26), so nothing holds it any more. The lead's proposal to the owner, 2026-12-26: it comes next, on the world with the new ground, trees and houses (task/building-plans) and not on main's old ground, with muted block colours beside the light (milestone/own-art's PLAN.md). DESIGN.md and PLAN.md here still speak of main and of blocks, and the "Out" above of the new ground: they are gone through before the first line of code, for the facets' directions above all. Its pictures and its build carry the questions under "For the owner". What lands after it is thought out in CARRIED.md, and each step gets a short design and a review of its own. mork-lead-1 is told which lines of the terrain's shader it means to change, since the cracks are drawn there.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
