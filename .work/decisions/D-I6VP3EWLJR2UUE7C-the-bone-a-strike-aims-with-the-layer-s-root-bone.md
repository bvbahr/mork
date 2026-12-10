---
status: accepted
date: 2026-12-10
read_if:
  - you change which arm strikes, or how the strike blends into the pose
refs:
  - content/packs/mork.body.libsonnet
  - core/src/actors/doll.rs#aim
---

# D-I6VP3EWLJR2UUE7C The bone a strike aims with, the layer's root bone and its fade are content per role

## Context
The strike is a layer over the gait and the pitch (slice/avatar DESIGN). Which arm strikes and how the layer blends are taste, and another game on the platform (D-3POLEMZNRYHNLS6C) may want a different body.

## Decision
The body pack names, per role (breaking, placing), the bone the strike aims along, and names the bone the action layer starts from and the time it fades in and out. The base content strikes with the left arm, as its jab clip does.

## Why
The platform keeps sim-facing and look-facing choices in content where a mod can change them (D-KLDRXVXUNT5YLWRL); a bone name in code would tie every game to this body's rig.

## Consequences
Changing the arm or the fade is a content edit, not a code change; the owner judges the 90 ms fade in play.
