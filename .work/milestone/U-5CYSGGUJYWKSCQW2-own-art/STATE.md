---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-21
success_criteria:
  - 'The shipped game draws no model of skelly-assets: the player, every zombie kind and every prop come from mork''s own pipeline'
  - The owner judges the look right in play, by day and by night
  - The look holds the standing frame budgets on the reference machine, or budgets the owner rules
  - A new model using existing mechanisms is added from source in the repository with no code change
---

# milestone/own-art

## Purpose
The game has a look of its own: Valheim's air and light over faceted shapes and faceted ground, with models built by a pipeline in this repository (D-CY5FH4CY3BX7P2ZV).

## Scope
In:
- the look: light, sky, fog, block surfaces and the way models are drawn
- a pipeline in this repository that builds mork's models from source, and the models of the player, the zombie kinds and the props
- what becomes of skelly-assets' rigs, clips and the composer's fixtures once its models are gone

Out:
- the ground's shape: slice/faceted-ground (U-4BNMJ2AID7YTGCND), which this look stands on
- the HUD and the UI's windows, whose look is content of its own (D-3UEHKHOBQGEXZVHF)
- sound

## Context & constraints
- The owner's direction is D-CY5FH4CY3BX7P2ZV, amended on 2026-12-23: Valheim is the reference for air and light, Deep Rock Galactic for shapes, and nothing of either is used.
- The look stays the owner's to judge; a study's shots are evidence, never approval.
- The picture is never darker than the sim's light (D-DN5S2O3ILYK6OQWP), and night keeps its look (D-POPK6KKQKG2YHS3Z) unless the owner rules otherwise.
- Terrain takes 5.44 to 5.46 of its 7 ms at p99 at the shipped view on the reference machine (main at d8aeb9d69, 2026-12-30, the base set's old ground), so about 1.5 ms is free there. Along the new ground's horizon it took 1.5 (2026-12-28).
- A mod's model gets the look by the same mechanism as the game's (D-3POLEMZNRYHNLS6C).


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
