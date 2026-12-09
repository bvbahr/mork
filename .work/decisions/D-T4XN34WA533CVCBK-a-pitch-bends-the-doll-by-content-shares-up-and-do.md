---
status: accepted
date: 2026-12-09
read_if:
  - you change how a doll shows where its player looks
  - you add a layer that bends bones by content shares
refs:
  - core/src/actors/layers.rs#apply_bend
  - core/src/actors/doll.rs#read_pitch
  - core/src/actors/doll.rs#Pitch
  - core/src/content/dolls.rs#PitchContent
---

# D-T4XN34WA533CVCBK A pitch bends the doll by content shares, up and down apart, each bone held to its rig limits

## Context
A player's pitch reaches other clients (task/pitch), and the doll must show where its player looks without a pose of its own per angle.

## Decision
A pitch bends the doll's upper body by content shares over named joints. Looking up and looking down each have their own shares, each set making the whole (the owner's split-up-down, 2026-12-09; base content up 20/40/40, down 30/30/40 over spine, neck and head). Each bone's bend is held to its rig limits on its own, and past the limits a steeper pitch bends no further.

## Why
The shares are content, so a body of other proportions, or another game's creature, bends its own way without code. Up and down differ in the body: looking up is carried by the neck and head, looking down by the spine, which brings the legs into view. Holding each bone to its own limit keeps the pose possible at any pitch the walk allows, at the cost of the head falling short of the look near straight up (the owner's pitch-up call kept 20/40/40, exact to 75 degrees).

## Consequences
A body's pitch is changed in dolls.json, not code; a new rig names its own bones and shares. A pose that needs the head exact near straight up needs wider joint limits in the rig, not larger shares. The arm's aim (slice/avatar) takes the residual pitch at the shoulder, so it does not rely on the head reaching the look.
