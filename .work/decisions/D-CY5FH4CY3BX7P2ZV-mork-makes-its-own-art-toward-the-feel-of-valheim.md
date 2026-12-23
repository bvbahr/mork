---
status: accepted
importance: structural
date: 2026-12-21
read_if:
  - you add, choose or commission a model, a texture, a clip or a block's surface
  - you change how terrain, actors or the sky are drawn
  - you move to a new skelly-assets release or ask skelly-assets for something
refs:
  - assets/skelly-release.json
  - content/shared/assets.ts
  - client/src/terrain.c
  - client/src/actors_render.c
---

# D-CY5FH4CY3BX7P2ZV mork makes its own art, toward the feel of Valheim on voxel ground smoothed by ramps; skelly-assets' models are placeholders until it does

## Context
mork drew its actors from skelly-assets, whose models are voxels, beside flat-coloured half-metre blocks. The owner, 2026-12-21, first asked for "an asset pipeline inside mork for mork's own stylistic approach", then named the look: "valheim graphics feel. Keep voxel terrain, but make it ramps (like deadvox in skelly) so the terrain becomes 'smoothed'", and then: "i think that makes it so we can't use skelly-assets - it simply doesn't lead to the feel of Valheim".

## Decision
- The look aims at Valheim's feel. The feel is the reference: no file, texture or model of Valheim's is used or copied.
- Amended by the owner, 2026-12-23: Valheim stays the reference for air and light alone. Shapes take after the faceted low-poly of Deep Rock Galactic, with the colours toned down for grit. The same bar holds: nothing of either game's is used or copied. How it comes out is task/look-study's to show and the owner's to choose.
- Settled by the owner, 2026-12-23, on the sheet look-facets: the faceted style is the look ("This style I like far more than the previous!"). Its warm, cold and in-between colours and light are not a choice between looks but states of one ambience: "we can accommodate all variants by way of relaying different ambient effects, like temperature, level of hostility, and other such things". What drives the ambience, and how it moves between states, is not yet designed.
- The owner, 2026-12-23, on the sheet look-things, said yes to building on the study's clothes and packs, tools and weapons, buildings and 1980s 4x4 in this style. The firearms' proportions are to be redone first.
- What is dug and built stays voxels. Natural ground is faceted, for the picture and for play alike (D-BBQJOQ6UQIO44Q34); the ramps that were to smooth it are stopped.
- mork builds its own models, through a pipeline in this repository. The models of skelly-assets are not part of the look.
- Until a model of mork's own replaces it, the pinned release's model is drawn as a placeholder, so that play is not held for art.

## Why
- skelly-assets' mobs and doll are voxels by construction, and a smooth copy of them is not offered, so no palette or light over them reaches the look the owner wants.
- Ramps were already wanted for vehicles; as the look's ground they serve every player at once.

## Consequences
- Whether the rigs, clips and the composer's fixtures (D-BRIC4XEFD4VCJ7SO, D-L5Z3CAXLHO5IQNRE) outlive the models is open: they carry motion, not look. milestone/own-art settles it with the owner, and those decisions hold until then. The owner's lead (2026-12-21): "we might want to use the UAL's model's rigging, though? Because that rig has many animations already", UAL being Quaternius' Universal Animation Library (CC0). D-L5Z3CAXLHO5IQNRE turned it down for skelly's doll, which the look no longer uses; task/look-study weighs it first.
- New asks to skelly-assets are weighed against the placeholder's short life.
