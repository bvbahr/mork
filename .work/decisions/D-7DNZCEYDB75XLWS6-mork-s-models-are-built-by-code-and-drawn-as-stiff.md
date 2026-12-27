---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you make a model, a skeleton or a clip for mork
  - you want to retire a model, rig, clip or check of skelly-assets
refs:
  - core/src/actors/doll.rs#Doll
  - core/src/actors/assemble.rs#assemble
  - core/src/actors/figure.rs#from_glb
  - tools/figures/bake.mjs
  - assets/figures.json
  - assets/ual.json
---

# D-7DNZCEYDB75XLWS6 mork's models are built by code and drawn as stiff parts, trying UAL's skeleton first; one moving zombie decides it

## Context
mork makes its own art (D-CY5FH4CY3BX7P2ZV), which left open how its models are made and on whose skeleton. The look study stood figures of mork's own on UAL's skeleton in single moments of its clips. Nothing has moved yet.

## Decision
The owner, 2026-12-23 (sheet look-study, models = code-ual):
- Models are written as source in this repository and baked to glTF. Each part hangs on one bone, as today.
- UAL's skeleton and clips are tried first, with one zombie of mork's own that walks, turns, strikes and flinches in the game.
- Skelly's figures, rigs, clips and checks stay until the owner finds that zombie no worse. If it fails, the same parts go on skelly's skeleton.

## Why
Code costs little for each model and needs nobody who models by hand. UAL brings many motions under CC0, on one skeleton that suits everything on two legs. Stiff parts keep the crowd's instancing and derived levels (D-R37EWRSJYI4E3JIJ), which skin that bends would not.

## Consequences
- Faces and hands stay simple, and an elbow is two pieces meeting.
- UAL has no ladder climb and no digging, so those clips are ours to make.
- The core reads the baked glTF only, so a model made by hand, a mod's among them, comes in by the same door.
- D-L5Z3CAXLHO5IQNRE and the fixtures of D-BRIC4XEFD4VCJ7SO hold until the zombie has passed.
