---
date: 2026-12-10
read_if:
  - you change the picture's light curve or its dim end
  - you rely on the never-darker test to judge how dark a place looks
refs:
  - core/src/content/view.rs#LightCurveContent
  - core/src/world/mesh/tests.rs#every_face_is_drawn_once_and_no_darker_than_the_sim_in_front_of_it
---

# L-T5XY2DZ3AMN4UOUG The never-darker test is on light levels, so it passes under any picture curve

## Observation
The never-darker rule (D-DN5S2O3ILYK6OQWP) is tested on light levels: each face's level against the sim's in front. It passes under any curve, so a curve that draws low levels near black meets its letter while a lit player looks hidden. The curve lives in each client's local view settings, which the server never has (task/night-tune).

## Why it matters
The rule's purpose at low levels is not held by its tests; a change to the curve needs its dim end judged by eye or by a threshold in shared content (D-IKUFEJPLYD5D3JUI), not by the never-darker test passing.
