---
phase: initialize
parent: U-TGB6SMWI4JWUHT5V
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - One source in content describes every building of the first set whole, and the loader, the checks and every count read that source and nothing else
  - Each check of a plan has an example that it refuses, naming the plan, the variant and the spot
  - Stairs, hatches, ladders and ways out are walked both ways by the step the game uses, for the player and for the zombie
---

# task/building-plans

## Purpose
Give buildings one source that content writes and everything else reads. The first try had two, an example in the design and a program that counted, and they described different houses.

## Scope
In:
- the format, settled on five whole plans and not on an excerpt: storeys, stairs and their openings, doors with hinge and open leaf, ladders with their side, slab, foundation, roof, bulkhead, stretch, looks
- the loader and its checks, with an example that each one refuses
- the counting program on the same source: ways through, far cells, faces, pages
- tested on its own, without a world

Out:
- laying plans in a world: with the new map's generator
- doors in use, covers, and what the roof is made of (task/roof-shape)

## Context & constraints
- What is settled is in slice/buildings' DESIGN.md: drawn plans, the order of stretch, mirror and turn, the rules for far cells.
- A mod adds its own plan by the same format, and load names what is wrong with it.
- The step on facets has no ladders and no step up onto blocks yet (task/facet-body, steps 4b and 5), so the third criterion waits for those.

## Next
Waits for a free slot. Then a planner settles the format on five whole plans. The kinds and their rooms stand: a town of them fits the frame (slice/buildings, DESIGN.md, section 5).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
