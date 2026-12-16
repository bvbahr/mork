---
status: accepted
date: 2026-12-15
read_if:
  - you change what counts as a mob seeing a player
  - you change perception's cost or the order of its tests
refs:
  - core/src/world/perception.rs#Viewer
  - core/src/world/perception.rs#judge_lit
  - core/src/world/perception.rs#in_range_and_fov
---

# D-U2CWQ3O45F3ORF2F A target is seen only where one voxel of its body is in view, lit enough for its distance and in line of sight

## Context
Seen needs a rule that a player can read from the screen, and a cost the 8 ms tick holds with eight lit players.

## Decision
A target is seen when one voxel of its body is within the viewer's field of view, lit at or above the shared `seen_from_level`, within the viewer's range at that voxel's light, and in line of sight. A cull on the full range and field comes first, so a target out of sight costs no light, and the line of sight, the dearest test, is walked last and only for voxels that passed the rest.

## Why
Judging the body's brightest light with a separate line of sight would see a player whose lit hand is behind a wall while their dark head shows; seen has to mean the same voxel is both lit and visible. The cull only says some voxel could pass, so a target straddling the field's edge, dark inside it and lit outside, stays unseen.

## Consequences
A target within range and view but behind a wall now has its light computed, which stays within one light per target a tick. A cheaper rule that judges the body as a whole would break the one-voxel meaning.
