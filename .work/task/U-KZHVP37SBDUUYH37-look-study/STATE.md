---
phase: execute
parent: U-5CYSGGUJYWKSCQW2
owner:
  - BR
  - claude
created: 2026-12-21
success_criteria:
  - The owner has chosen a look toward Valheim's feel from frames the real client drew, sloped ground and an actor in one frame, by day and by night.
  - A decision says how mork's models are made and drawn, and whether skelly-assets' rigs, clips and composer outlive its models.
  - The chosen look's cost is judged on the reference machine against the terrain and actor budgets.
---

# task/look-study

## Purpose
Find what gives mork Valheim's feel, and what it costs, before a pipeline is built on a guess.

## Scope
In:
- which parts of the picture carry the feel (light, sky, fog, block surfaces, model shape and surface, post), each tried in the real client on a study branch
- frames for the owner to choose from, on a dert sheet the reviewer has read first
- the options for making mork's own models, with what each needs of rigs, clips and the composer

Out:
- anything merged to main: the study branch is thrown away, and the chosen parts are built as tasks of their own
- the pipeline and the models themselves

## Context & constraints
- Direction: D-CY5FH4CY3BX7P2ZV. The origin below was written before it, so where the two differ the decision holds: the models of skelly-assets are not part of the look.
- Slopes are not drawn on main yet (slice/ramps), so the study may fake them for its frames, and says so on the sheet.
- Milestone/own-art's constraints hold for whatever the study recommends.
- The owner's lead for the models (2026-12-21) is UAL's rig, "because that rig has many animations already": the leading candidate, tested rather than assumed. The Standard file skelly-assets vendors has one skin of 65 joints and 43 clips, CC0 by its README. mork reads neither glTF skeletons nor glTF clips today, and D-L5Z3CAXLHO5IQNRE's refusal of UAL rested on skelly's doll, so it is open again.

### Origin
Promoted from backlog: B-MDD5BEPLW3XSQSLL mork's own look: choose a style, then a style stage of our own over the skelly-assets source

### Why
The owner, 2026-12-21: mork uses skelly-assets, "but i think we should explore building an asset pipeline inside mork for mork's own stylistic approach".

What mork draws today does not read as one style. Measured at skelly-assets v0.16.0: terrain is flat-coloured half-metre blocks, the three mobs are voxels of 5 to 7 cm (about 2000 to 2800 triangles each), and the player's doll parts are mostly on a 6 mm grid. mork takes few models from the release (three mobs and the doll) but depends deeply on its rigs, clips and composer (D-BRIC4XEFD4VCJ7SO).

### Done-when
- The owner has chosen a style from looks drawn in the real client, terrain and actors in one frame, by day and by night.
- A decision says which of shape, rig, motion and look mork owns, and which stay skelly-assets'.
- The chosen look's cost is judged on the reference machine against the terrain and actor budgets.

### Notes
The lead's first take, not yet reviewed: skelly-assets keeps shape, rigs and clips, so the composer's fixtures still hold; mork owns a style stage (grain, palette, surface) and makes its own block surfaces. A full pipeline of our own would replace generators of about 70,000 lines. mobgen already takes a voxel size as an override; whether its shapes hold at a coarser grain is untested.

Terrain's GPU time has 4 % headroom at the shipped view (B-4DRR7ZRHKC6N355G), so a look that adds cost per terrain pixel needs that room found first.

If the stage runs at load, a mod's model gets the look too, as actor LOD does (D-R37EWRSJYI4E3JIJ); if it runs at build, start-up pays nothing.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The planner role studies the look on branch task/look-study (never merged) and drafts DESIGN.md and the owner's sheet; the reviewer reads both before the owner sees the sheet.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
