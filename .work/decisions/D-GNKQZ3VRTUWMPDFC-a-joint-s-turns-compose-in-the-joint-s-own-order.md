---
status: accepted
date: 2026-12-09
read_if:
  - you add a layer that reads, clamps or turns a joint's angles
  - you move to a skelly-assets release that adds a joint order
refs:
  - core/src/actors/rig.rs#Joint
  - core/src/actors/layers.rs#joint_angles
  - core/src/actors/layers.rs#joint_rotation
  - core/src/actors/layers.rs#held
  - core/src/actors/layers.rs#apply_bend
  - tools/fixtures/dolls.mjs#jointSamples
---

# D-GNKQZ3VRTUWMPDFC A joint's turns compose in the joint's own order

## Context
A doll's rig, from skelly-assets, names joints whose twist is the innermost turn (a forearm pronates), while every mob bone abducts, twists, then flexes. Until task/twist-order mork read and built every joint in the mob order, so a twist-last bone was refused as a pitch bone at load (task/pitch) and its limits could not be held truly.

## Decision
- A joint's turns compose in the joint's own order, as skelly-assets' site/kinematics.mjs composes them: a ball joint abducts, twists, then flexes (innermost); one that pronates flexes, abducts, then twists (innermost).
- The order is the joint's (`rig::Joint::pronates`, read from a doll's rig, false on every mob bone, so the mob convention is the ball joint's throughout).
- Limits hold the turns read in that order (`layers::held`), and a bend turns the joint's flex in it, keeping twist and abduct (`layers::apply_bend`), so a twist-last bone is held and bent as any other.

## Why
The doll's angles are authored against skelly-assets' kinematics, so reading them in any other order gives a different pose than the one the content was made for. Rejected: refusing twist-last bones where they matter (task/pitch's load-time refusal), which kept content from bending a forearm; and a separate runtime layer that re-reads pronating joints, which would split one joint's meaning across two places. One flag on the joint keeps every layer reading the same turns.

## Consequences
- Content may name a twist-last bone as a pitch bone (D-T4XN34WA533CVCBK); the load-time refusal of task/pitch is lifted.
- The fixtures hold both orders to the reference within 1e-11 (D-BRIC4XEFD4VCJ7SO).
- A skelly-assets release that adds a joint order adds a case to the joint, not a layer.
