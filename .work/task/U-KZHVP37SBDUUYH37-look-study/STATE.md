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
Round two stands on task/look-study (86c9579e): faceted ground, figures, trees, rocks and props under the air and light of round one, as `warm` (worn, dusty) and `cold` (bleak), each at noon, by night and in a cave (`client/look/frames.sh`). It is over the frame's budget as prototyped, so in this order:
1. The facets baked once instead of worked out at every corner of every frame, then timed again on the reference machine, `msaa` and `smooth-edges` for the far ground among it.
2. A sheet with the look question alone, warm and cold side by side, with its cost and what is faked, which the reviewer reads first.

Texture grain and larger pixels are dropped from the round: the owner took "gritty and pixelly" back.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- 2026-12-22, the owner: the topology of the default map was never designed, ruled or agreed upon, and a much flatter world might make the work much easier. The records agree: D-QM2KRIGLVLWDQP7E rules that the shape numbers are content, and none rules the shape. The sheet's relief question asks it; it has no answer yet.
- The owner (sheet look-study, 2026-12-23): look = no option picked, "the direction is all right, but it needs to be more gritty and perhaps pixelly"; distant-ground = steps, "but maybe we can antialias the far terrain?"; models = code-ual; relief = mixed. The look itself is therefore not chosen yet.
- The owner, 2026-12-23, in session, on the next round: "'gritty and pixelly' might not be reflective of the direction", and "i think it'd be interesting to explore a direction where we'd be inspired by the low-poly type feel of Deep Rock Galactic while toning the colors down to make for a more gritty feel". Asked what draws them to it: "faceted shapes, no doubt - it's simple yet good looking". Warm and worn, or cold and bleak: "i think we should spike both and eyeball it". Whether it replaces Valheim, or Valheim's air and light stay over such shapes: "yes, the second one".
- Round two's first timing, 2026-12-23, `mise run deploy look-study frame` at 86c9579e, viewpoint `horizon` of `base`, no crowd and none of the study's figures; GPU mean in ms, whole frame / terrain: plain 4.8 / 3.2, round one's look 10.1 / 4.5, warm 17.0 / 11.4, cold 17.0 / 11.4, warm with `msaa` 20.6 / 13.3, warm with `smooth-edges` 18.5 / 11.4. At `near`, warm 21.5 / 17.4. The facets alone are 7.8 of terrain's 8.3 ms over plain; the shadows are 0.5 and bloom and tone 2.1 of the frame.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the look mork builds, its parts and their order, once the owner has answered the sheet `look-study`
- [x] decision: mork's models are built from source to glTF and drawn rigid; a moving, layered zombie_1 on UAL's skeleton decides whether its rig and clips replace skelly's. D-L5Z3CAXLHO5IQNRE and D-BRIC4XEFD4VCJ7SO's fixtures stand until it has
- [ ] learning: in UAL1's free file only the pelvis is moved by any of the 43 clips, every other joint only turns, so its clips fit the core's pose form (one root, a rotation per bone) with nothing lost
- [ ] learning: the look as prototyped takes 14.3 to 14.5 ms p99 of the frame's 14 at the measured view with no crowd; at the median the sky is 1.2 ms of it, a full-size tone pass 0.9 and the bloom 1.3, together more than all it adds to terrain
- [ ] learning: a frame run that draws no actor exits 1 for the missing `timing gpu-actors` line, though its shots are whole
- [x] backlog: the world's relief as the owner chooses on the sheet, with trees and rocks in the same change of the generator, since each starts worlds anew
- [ ] backlog: a player in the sun's shade looks half hidden and is seen as in the open; the sim's light knows no sun
- [ ] backlog: facets are only drawn; where the owner chooses them, walking, aim and collision must follow the drawn ground, which is sim work
- [ ] backlog: at base's `cave` viewpoint the client never meshes 560 to 2,200 of the view's 27,225 chunks, the plain look too, as the study's settling counted; not looked into
